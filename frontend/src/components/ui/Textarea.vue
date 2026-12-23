<script setup lang="ts">
import { computed, useId } from 'vue';
import { AlertCircle } from 'lucide-vue-next';

const props = withDefaults(
  defineProps<{
    modelValue: string;
    label?: string;
    hint?: string;
    error?: string;
    placeholder?: string;
    rows?: number;
    disabled?: boolean;
    mono?: boolean;
  }>(),
  { rows: 4, disabled: false, mono: false },
);

const emit = defineEmits<{ 'update:modelValue': [value: string] }>();
defineOptions({ inheritAttrs: false });

const uid = useId();
const textareaId = computed(() => `textarea-${uid}`);
const describedBy = computed(() => {
  const ids: string[] = [];
  if (props.hint) ids.push(`${textareaId.value}-hint`);
  if (props.error) ids.push(`${textareaId.value}-error`);
  return ids.length ? ids.join(' ') : undefined;
});
</script>

<template>
  <div class="w-full">
    <label
      v-if="label"
      :for="textareaId"
      class="mb-1.5 flex items-center justify-between text-[13px] font-medium leading-[1.35] text-muted"
    >
      {{ label }}
      <slot name="labelAction" />
    </label>
    <textarea
      :id="textareaId"
      :value="modelValue"
      :rows="rows"
      :placeholder="placeholder"
      :disabled="disabled"
      :aria-invalid="error ? 'true' : undefined"
      :aria-describedby="describedBy"
      class="input-base resize-y leading-relaxed"
      :class="[mono ? 'font-mono text-[13px]' : '', error ? 'border-red/70 focus:border-red focus:ring-red/30' : '']"
      v-bind="$attrs"
      @input="emit('update:modelValue', ($event.target as HTMLTextAreaElement).value)"
    />
    <p v-if="hint && !error" :id="`${textareaId}-hint`" class="mt-1.5 text-[12px] leading-relaxed text-muted">
      {{ hint }}
    </p>
    <p v-if="error" :id="`${textareaId}-error`" class="mt-1.5 flex items-start gap-1.5 text-[12px] leading-relaxed text-red-hi">
      <AlertCircle :size="12" class="mt-0.5 shrink-0" />
      {{ error }}
    </p>
  </div>
</template>