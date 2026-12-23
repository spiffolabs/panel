<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';

const props = withDefaults(
  defineProps<{
    modelValue: string;
    ariaLabel?: string;
    readOnly?: boolean;
  }>(),
  { ariaLabel: undefined, readOnly: false },
);

const emit = defineEmits<{ 'update:modelValue': [value: string] }>();
const { t } = useI18n();
const textareaRef = ref<HTMLTextAreaElement | null>(null);
const scrollTop = ref(0);

const lineCount = computed(() => Math.max(1, props.modelValue.split('\n').length));
const lineNumbers = computed(() => Array.from({ length: lineCount.value }, (_, index) => index + 1));

function onScroll() {
  scrollTop.value = textareaRef.value?.scrollTop ?? 0;
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    textareaRef.value?.blur();
    return;
  }
  if (event.key !== 'Tab') return;
  // Allow keyboard users to leave the editor (no keyboard trap): Shift+Tab and
  // Ctrl/Meta/Alt+Tab keep their native focus navigation, while a plain Tab
  // keeps the editor's two-space indent convenience.
  if (event.shiftKey || event.ctrlKey || event.metaKey || event.altKey) return;
  event.preventDefault();
  const textarea = textareaRef.value;
  if (!textarea || props.readOnly) return;
  const start = textarea.selectionStart;
  const end = textarea.selectionEnd;
  const next = `${props.modelValue.slice(0, start)}  ${props.modelValue.slice(end)}`;
  emit('update:modelValue', next);
  requestAnimationFrame(() => {
    textarea.selectionStart = textarea.selectionEnd = start + 2;
  });
}
</script>

<template>
  <div
    class="relative flex h-full overflow-hidden rounded-md border border-line bg-inset font-mono text-[14px] leading-6 transition-colors focus-within:border-linehi"
  >
    <div class="w-14 shrink-0 overflow-hidden border-r border-line/60 bg-inset py-3 text-right" aria-hidden="true">
      <div :style="{ transform: `translateY(-${scrollTop}px)` }">
        <div v-for="number in lineNumbers" :key="number" class="pr-3 text-[12px] leading-6 text-faint">
          {{ number }}
        </div>
      </div>
    </div>
    <textarea
      ref="textareaRef"
      :value="modelValue"
      :readonly="readOnly"
      :aria-label="ariaLabel ?? t('ui.codeEditor.defaultLabel')"
      spellcheck="false"
      wrap="off"
      class="h-full min-h-0 flex-1 resize-none overflow-auto bg-transparent px-3 py-3 text-ink outline-none placeholder:text-faint scroll-thin"
      @input="emit('update:modelValue', ($event.target as HTMLTextAreaElement).value)"
      @scroll="onScroll"
      @keydown="onKeydown"
    />
  </div>
</template>