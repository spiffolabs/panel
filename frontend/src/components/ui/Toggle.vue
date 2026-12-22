<script setup lang="ts">
import { useId } from 'vue';
import { useI18n } from 'vue-i18n';

const props = withDefaults(
  defineProps<{
    modelValue: boolean;
    label?: string;
    description?: string;
    disabled?: boolean;
    ariaLabel?: string;
  }>(),
  { disabled: false },
);

const emit = defineEmits<{ 'update:modelValue': [value: boolean] }>();
const { t } = useI18n();
const uid = useId();
const labelId = `toggle-label-${uid}`;
const descriptionId = `toggle-desc-${uid}`;

function toggle() {
  if (!props.disabled) emit('update:modelValue', !props.modelValue);
}
</script>

<template>
  <div class="flex items-start justify-between gap-4">
    <div v-if="label" class="min-w-0" :id="labelId" @click="toggle">
      <p class="text-[13px] font-medium leading-5 text-ink" :class="disabled ? 'opacity-60' : ''">
        {{ label }}
      </p>
      <p v-if="description" :id="descriptionId" class="mt-0.5 text-[11px] leading-relaxed text-faint">
        {{ description }}
      </p>
    </div>
    <button
      type="button"
      role="switch"
      :aria-checked="modelValue"
      :aria-label="!label ? ariaLabel || t('ui.toggle.defaultLabel') : undefined"
      :aria-labelledby="label ? labelId : undefined"
      :aria-describedby="description ? descriptionId : undefined"
      :disabled="disabled"
      class="relative mt-0.5 h-5 w-9 shrink-0 rounded-full border transition-colors duration-200 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-orange disabled:cursor-not-allowed disabled:opacity-40"
      :class="modelValue ? 'border-lime/60 bg-lime/20' : 'border-linehi bg-elev'"
      @click="toggle"
    >
      <span
        class="absolute top-1/2 h-3 w-3 -translate-y-1/2 rounded-full transition-all duration-200"
        :class="modelValue ? 'left-[18px] bg-lime shadow-[0_0_8px_rgba(184,243,74,0.6)]' : 'left-[3px] bg-faint'"
      />
    </button>
  </div>
</template>