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
      <p class="text-[14px] font-medium leading-5 text-ink" :class="disabled ? 'opacity-60' : ''">
        {{ label }}
      </p>
      <p v-if="description" :id="descriptionId" class="mt-1 text-[13px] leading-relaxed text-muted">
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
      class="relative mt-0.5 h-7 w-12 shrink-0 rounded-full border transition-colors duration-150 ease-standard after:absolute after:-inset-2 after:content-[''] focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-orange disabled:cursor-not-allowed disabled:opacity-55"
      :class="modelValue ? 'border-lime/60 bg-lime/20' : 'border-linehi bg-elev'"
      @click="toggle"
    >
      <span
        class="absolute top-1/2 h-4 w-4 -translate-y-1/2 rounded-full transition-all duration-150 ease-standard"
        :class="modelValue ? 'left-[25px] bg-lime' : 'left-[3px] bg-faint'"
      />
    </button>
  </div>
</template>