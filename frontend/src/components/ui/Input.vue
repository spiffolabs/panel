<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { AlertCircle, Eye, EyeOff } from 'lucide-vue-next';
import { useId } from 'vue';

const props = withDefaults(
  defineProps<{
    modelValue: string | number;
    label?: string;
    hint?: string;
    error?: string;
    type?: string;
    placeholder?: string;
    disabled?: boolean;
    required?: boolean;
    autocomplete?: string;
    mono?: boolean;
    revealable?: boolean;
    suffix?: string;
    prefix?: string;
    inputmode?: 'text' | 'numeric' | 'decimal' | 'email' | 'tel' | 'search' | 'url';
    min?: number | string;
    max?: number | string;
    step?: number | string;
  }>(),
  { type: 'text', disabled: false, required: false, mono: false, revealable: false },
);

const emit = defineEmits<{ 'update:modelValue': [value: string | number] }>();
const { t } = useI18n();

defineOptions({ inheritAttrs: false });

const uid = useId();
const inputId = computed(() => `input-${uid}`);
const describedBy = computed(() => {
  const ids: string[] = [];
  if (props.hint) ids.push(`${inputId.value}-hint`);
  if (props.error) ids.push(`${inputId.value}-error`);
  return ids.length ? ids.join(' ') : undefined;
});

const revealed = ref(false);
const inputType = computed(() => (props.revealable && revealed.value ? 'text' : props.type));

function onInput(event: Event) {
  const target = event.target as HTMLInputElement;
  if (props.type === 'number') {
    emit('update:modelValue', target.value === '' ? '' : Number(target.value));
  } else {
    emit('update:modelValue', target.value);
  }
}
</script>

<template>
  <div class="w-full">
    <label
      v-if="label"
      :for="inputId"
      class="mb-1.5 flex items-center justify-between gap-2 text-[13px] font-medium leading-[1.35] text-muted"
    >
      <span>{{ label }} <span v-if="required" class="text-orange">*</span></span>
      <slot name="labelAction" />
    </label>
    <div class="relative">
      <span
        v-if="prefix"
        class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 font-mono text-xs text-faint"
      >{{ prefix }}</span>
      <input
        :id="inputId"
        :type="inputType"
        :value="modelValue"
        :placeholder="placeholder"
        :disabled="disabled"
        :required="required"
        :autocomplete="autocomplete"
        :inputmode="inputmode"
        :min="min"
        :max="max"
        :step="step"
        :aria-invalid="error ? 'true' : undefined"
        :aria-describedby="describedBy"
        class="input-base"
        :class="[
          mono ? 'font-mono text-[13px] tabular-nums' : '',
          error ? 'border-red/70 focus:border-red focus:ring-red/30' : '',
          prefix ? 'pl-9' : '',
          suffix ? 'pr-14' : '',
          revealable ? 'pr-12' : '',
        ]"
        v-bind="$attrs"
        @input="onInput"
      />
      <span
        v-if="suffix"
        class="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 font-mono text-[11px] tracking-wide text-faint"
      >{{ suffix }}</span>
      <button
        v-if="revealable"
        type="button"
        class="absolute right-0 top-0 flex h-full w-10 items-center justify-center rounded text-faint transition-colors hover:text-ink"
        :aria-label="revealed ? t('common.hidePassword') : t('common.showPassword')"
        @click="revealed = !revealed"
      >
        <EyeOff v-if="revealed" :size="15" aria-hidden="true" />
        <Eye v-else :size="15" aria-hidden="true" />
      </button>
    </div>
    <p v-if="hint && !error" :id="`${inputId}-hint`" class="mt-1.5 text-[12px] leading-relaxed text-muted">
      {{ hint }}
    </p>
    <p v-if="error" :id="`${inputId}-error`" class="mt-1.5 flex items-start gap-1.5 text-[12px] leading-relaxed text-red-hi">
      <AlertCircle :size="12" class="mt-0.5 shrink-0" />
      {{ error }}
    </p>
  </div>
</template>