<script setup lang="ts">
import { computed, useId } from 'vue';
import { ChevronDown, AlertCircle } from 'lucide-vue-next';

export interface SelectOption {
  label: string;
  value: string;
  disabled?: boolean;
}

const props = withDefaults(
  defineProps<{
    modelValue: string;
    label?: string;
    hint?: string;
    error?: string;
    options: SelectOption[];
    placeholder?: string;
    disabled?: boolean;
    mono?: boolean;
  }>(),
  { disabled: false, mono: false },
);

defineEmits<{ 'update:modelValue': [value: string] }>();
defineOptions({ inheritAttrs: false });

const uid = useId();
const selectId = computed(() => `select-${uid}`);
const describedBy = computed(() => {
  const ids: string[] = [];
  if (props.hint) ids.push(`${selectId.value}-hint`);
  if (props.error) ids.push(`${selectId.value}-error`);
  return ids.length ? ids.join(' ') : undefined;
});
</script>

<template>
  <div class="w-full">
    <label v-if="label" :for="selectId" class="mb-1.5 block text-[13px] font-medium leading-[1.35] text-muted">
      {{ label }}
    </label>
    <div class="relative">
      <select
        :id="selectId"
        :value="modelValue"
        :disabled="disabled"
        :aria-invalid="error ? 'true' : undefined"
        :aria-describedby="describedBy"
        class="input-base appearance-none pr-8"
        :class="[mono ? 'font-mono text-[13px]' : '', error ? 'border-red/70' : '']"
        v-bind="$attrs"
        @change="$emit('update:modelValue', ($event.target as HTMLSelectElement).value)"
      >
        <option v-if="placeholder" value="" disabled>{{ placeholder }}</option>
        <option
          v-for="option in options"
          :key="option.value"
          :value="option.value"
          :disabled="option.disabled"
        >
          {{ option.label }}
        </option>
      </select>
      <ChevronDown
        :size="14"
        class="pointer-events-none absolute right-2.5 top-1/2 -translate-y-1/2 text-faint"
      />
    </div>
    <p v-if="hint && !error" :id="`${selectId}-hint`" class="mt-1.5 text-[12px] leading-relaxed text-muted">{{ hint }}</p>
    <p v-if="error" :id="`${selectId}-error`" class="mt-1.5 flex items-start gap-1.5 text-[12px] leading-relaxed text-red-hi">
      <AlertCircle :size="12" class="mt-0.5 shrink-0" />
      {{ error }}
    </p>
  </div>
</template>