<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, useId, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { getCommandSuggestions, type CommandSuggestion } from '@/lib/commandSuggestions';

const props = withDefaults(
  defineProps<{
    modelValue: string;
    inputLabel: string;
    placeholder?: string;
    hint?: string;
    disabled?: boolean;
  }>(),
  { disabled: false },
);

const emit = defineEmits<{
  'update:modelValue': [value: string];
  submit: [];
  'history-prev': [];
  'history-next': [];
}>();

const { t } = useI18n();

const uid = useId();
const listboxId = `command-suggestions-${uid}`;
const hintId = `command-hint-${uid}`;

const inputEl = ref<HTMLInputElement | null>(null);
const composing = ref(false);
const caretAtEnd = ref(true);
const hasSelection = ref(false);
const dismissed = ref(false);
const activeIndex = ref(-1);
const debouncedValue = ref(props.modelValue);
const scrollLeft = ref(0);

let debounceTimer: number | undefined;
let justAccepted = false;

function updateCaretState() {
  const el = inputEl.value;
  if (!el) {
    caretAtEnd.value = false;
    hasSelection.value = false;
    return;
  }
  caretAtEnd.value =
    el.selectionStart === el.value.length && el.selectionEnd === el.value.length;
  hasSelection.value = el.selectionStart !== el.selectionEnd;
  scrollLeft.value = el.scrollLeft;
}

function scheduleSuggestions() {
  window.clearTimeout(debounceTimer);
  if (composing.value) return;
  debounceTimer = window.setTimeout(() => {
    if (composing.value) return;
    debouncedValue.value = props.modelValue;
    updateCaretState();
  }, 150);
}

const result = computed(() => {
  if (
    props.disabled ||
    composing.value ||
    dismissed.value ||
    !caretAtEnd.value ||
    hasSelection.value ||
    debouncedValue.value !== props.modelValue
  ) {
    return null;
  }
  return getCommandSuggestions(props.modelValue);
});

const suggestions = computed<CommandSuggestion[]>(() => result.value?.suggestions ?? []);
const listOpen = computed(() => suggestions.value.length > 1);
const activeCandidate = computed<CommandSuggestion | null>(() => {
  if (!suggestions.value.length) return null;
  if (activeIndex.value >= 0 && activeIndex.value < suggestions.value.length) {
    return suggestions.value[activeIndex.value] ?? null;
  }
  return suggestions.value[0] ?? null;
});
const ghostSuffix = computed(() => {
  const current = result.value;
  const candidate = activeCandidate.value;
  if (!current || !candidate) return '';
  if (!candidate.value.toLowerCase().startsWith(current.typed.toLowerCase())) return '';
  return candidate.value.slice(current.typed.length);
});
const ghostVisible = computed(() => Boolean(result.value && ghostSuffix.value));

const announcement = computed(() => {
  const count = suggestions.value.length;
  if (!count) return '';
  const selected =
    activeIndex.value >= 0 && activeIndex.value < count
      ? suggestions.value[activeIndex.value] ?? null
      : null;
  if (listOpen.value && selected) {
    return t('console.suggestions.announceSelected', {
      count,
      selected: selected.value,
    });
  }
  return t('console.suggestions.announceCount', { count }, count);
});

function optionId(index: number): string {
  return `${listboxId}-option-${index}`;
}

function description(item: CommandSuggestion): string {
  return item.descriptionKey ? t(item.descriptionKey as never) : '';
}

function acceptCandidate(index?: number) {
  const current = result.value;
  const list = suggestions.value;
  if (!current || !list.length) return;
  const targetIndex = index ?? (activeIndex.value >= 0 ? activeIndex.value : 0);
  const candidate = list[targetIndex];
  if (!candidate) return;
  const nextValue = `${props.modelValue.slice(0, current.replaceStart)}${candidate.value}${props.modelValue.slice(current.replaceEnd)}`;
  dismissed.value = true;
  activeIndex.value = -1;
  justAccepted = true;
  emit('update:modelValue', nextValue);
  void nextTick(() => {
    const el = inputEl.value;
    if (el) {
      el.value = nextValue;
      el.focus();
      const caret = current.replaceStart + candidate.value.length;
      el.setSelectionRange(caret, caret);
      updateCaretState();
    }
    justAccepted = false;
  });
}

function onInput(event: Event) {
  const el = event.target as HTMLInputElement;
  dismissed.value = false;
  activeIndex.value = -1;
  updateCaretState();
  emit('update:modelValue', el.value);
  scheduleSuggestions();
}

function onCompositionStart() {
  composing.value = true;
  activeIndex.value = -1;
  window.clearTimeout(debounceTimer);
}

function onCompositionEnd() {
  composing.value = false;
  dismissed.value = false;
  activeIndex.value = -1;
  updateCaretState();
  scheduleSuggestions();
}

function onKeydown(event: KeyboardEvent) {
  if (event.isComposing || composing.value || (event as KeyboardEvent & { keyCode?: number }).keyCode === 229) {
    return;
  }
  if (props.disabled) return;

  const open = result.value !== null;
  const list = suggestions.value;

  if (event.key === 'Escape') {
    if (open || listOpen.value || ghostVisible.value) {
      event.preventDefault();
      event.stopPropagation();
      dismissed.value = true;
      activeIndex.value = -1;
    }
    return;
  }

  if (
    event.key === 'Tab' &&
    !event.shiftKey &&
    !event.altKey &&
    !event.ctrlKey &&
    !event.metaKey
  ) {
    if (open && list.length) {
      event.preventDefault();
      acceptCandidate();
    }
    return;
  }

  if (event.key === 'ArrowDown') {
    event.preventDefault();
    if (listOpen.value) {
      activeIndex.value =
        activeIndex.value < list.length - 1 ? activeIndex.value + 1 : 0;
    } else {
      emit('history-next');
    }
    return;
  }

  if (event.key === 'ArrowUp') {
    event.preventDefault();
    if (listOpen.value) {
      activeIndex.value =
        activeIndex.value > 0 ? activeIndex.value - 1 : list.length - 1;
    } else {
      emit('history-prev');
    }
    return;
  }

  if (
    event.key === 'ArrowRight' &&
    !event.shiftKey &&
    !event.altKey &&
    !event.ctrlKey &&
    !event.metaKey
  ) {
    const el = inputEl.value;
    const atEnd = Boolean(
      el &&
        el.selectionStart === el.value.length &&
        el.selectionEnd === el.value.length,
    );
    if (atEnd && open && list.length) {
      event.preventDefault();
      acceptCandidate();
    }
    return;
  }

  if (event.key === 'Enter') {
    if (listOpen.value && activeIndex.value >= 0 && list[activeIndex.value]) {
      event.preventDefault();
      acceptCandidate(activeIndex.value);
      return;
    }
    event.preventDefault();
    emit('submit');
  }
}

function onKeyup() {
  updateCaretState();
}

function onScroll() {
  if (inputEl.value) scrollLeft.value = inputEl.value.scrollLeft;
}

function focus() {
  inputEl.value?.focus();
  void nextTick(updateCaretState);
}

watch(
  () => props.modelValue,
  (value) => {
    if (composing.value) return;
    if (justAccepted) {
      activeIndex.value = -1;
      debouncedValue.value = value;
      return;
    }
    dismissed.value = false;
    activeIndex.value = -1;
    scheduleSuggestions();
    void nextTick(updateCaretState);
  },
);

onBeforeUnmount(() => {
  window.clearTimeout(debounceTimer);
});

defineExpose({ focus });
</script>

<template>
  <div class="relative min-w-0 flex-1">
    <div class="relative flex min-w-0 items-center">
      <div
        aria-hidden="true"
        class="pointer-events-none absolute inset-0 flex items-center overflow-hidden whitespace-pre font-mono text-[15px] leading-6"
      >
        <span
          class="shrink-0"
          :style="{ transform: `translateX(-${scrollLeft}px)` }"
          ><span class="invisible">{{ modelValue }}</span
          ><span v-if="ghostVisible" class="text-olive/[0.55]">{{ ghostSuffix }}</span></span
        >
      </div>
      <input
        ref="inputEl"
        :value="modelValue"
        type="text"
        :disabled="disabled"
        :placeholder="placeholder"
        :aria-label="inputLabel"
        :aria-describedby="hint ? hintId : undefined"
        role="combobox"
        aria-autocomplete="list"
        aria-haspopup="listbox"
        :aria-expanded="listOpen ? 'true' : 'false'"
        :aria-controls="listOpen ? listboxId : undefined"
        :aria-activedescendant="listOpen && activeIndex >= 0 ? optionId(activeIndex) : undefined"
        autocomplete="off"
        autocapitalize="off"
        autocorrect="off"
        spellcheck="false"
        class="relative min-w-0 w-full bg-transparent p-0 font-mono text-[15px] leading-6 text-ink outline-none placeholder:text-faint disabled:cursor-not-allowed"
        @input="onInput"
        @keydown="onKeydown"
        @keyup="onKeyup"
        @click="updateCaretState"
        @select="updateCaretState"
        @focus="updateCaretState"
        @scroll="onScroll"
        @compositionstart="onCompositionStart"
        @compositionend="onCompositionEnd"
      />
    </div>

    <span v-if="hint" :id="hintId" class="sr-only">{{ hint }}</span>

    <ul
      v-if="listOpen"
      :id="listboxId"
      role="listbox"
      :aria-label="t('console.suggestions.listLabel')"
      class="scroll-thin absolute bottom-full left-0 z-30 mb-2 max-h-64 w-full max-w-md overflow-y-auto rounded-md border border-linehi bg-panel2 p-1.5 shadow-lift"
    >
      <li
        v-for="(item, index) in suggestions"
        :id="optionId(index)"
        :key="item.key"
        role="option"
        :aria-selected="index === activeIndex"
        class="flex min-h-11 w-full cursor-pointer items-center gap-3 rounded-md border-l-2 px-3 py-2 text-left font-mono text-[14px] transition-colors duration-150"
        :class="
          index === activeIndex
            ? 'border-orange bg-orange/[0.14] text-ink'
            : 'border-transparent text-muted hover:bg-panel hover:text-ink'
        "
        @mousedown.prevent
        @click="acceptCandidate(index)"
      >
        <span class="truncate text-ink">{{ item.value }}</span>
        <span
          v-if="item.descriptionKey"
          class="min-w-0 flex-1 truncate text-right font-sans text-[13px] text-muted"
        >
          {{ description(item) }}
        </span>
      </li>
    </ul>

    <div class="sr-only" role="status" aria-live="polite" aria-atomic="true">
      {{ announcement }}
    </div>
  </div>
</template>
