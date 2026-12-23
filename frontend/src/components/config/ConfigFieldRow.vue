<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { AlertCircle, Plus, X } from 'lucide-vue-next';
import Input from '@/components/ui/Input.vue';
import Select from '@/components/ui/Select.vue';
import Textarea from '@/components/ui/Textarea.vue';
import Toggle from '@/components/ui/Toggle.vue';
import InfoHint from '@/components/ui/InfoHint.vue';
import { localizeConfigField } from '@/lib/configLabels';
import type { ConfigField, ConfigValue } from '@/types/api';

const props = withDefaults(
  defineProps<{
    field: ConfigField;
    error?: string;
    dirty?: boolean;
    disabled?: boolean;
  }>(),
  { dirty: false, disabled: false },
);

const emit = defineEmits<{ update: [value: ConfigValue] }>();
const { t, locale } = useI18n();

const localizedField = computed(() => localizeConfigField(props.field, locale.value));
const fieldLabel = computed(() => localizedField.value.label);
const fieldDescription = computed(() => localizedField.value.description);

const listInput = ref('');

const isWide = computed(() => props.field.type === 'multiline' || props.field.type === 'list');
const isSecret = computed(() => /password|secret|token/i.test(props.field.key));
const hasRange = computed(
  () => props.field.type === 'number' && props.field.min !== undefined && props.field.max !== undefined,
);

const numberStep = computed(() => {
  const value = Number(props.field.value);
  const min = props.field.min ?? 0;
  const max = props.field.max ?? 100;
  if (!Number.isInteger(value) || !Number.isInteger(min) || !Number.isInteger(max)) return 0.1;
  return 1;
});

const numericValue = computed(() => {
  const value = Number(props.field.value);
  return Number.isFinite(value) ? value : (props.field.min ?? 0);
});

const listDelimiter = computed(() => {
  if (props.field.key === 'Mods' || props.field.key === 'WorkshopItems') return ';';
  return String(props.field.value).includes(';') ? ';' : ',';
});

const listItems = computed(() =>
  String(props.field.value ?? '')
    .split(/[;,]/)
    .map((item) => item.trim())
    .filter(Boolean),
);

function setNumber(value: string | number) {
  const parsed = typeof value === 'number' ? value : Number(value);
  if (Number.isFinite(parsed)) emit('update', parsed);
}

function addListItem() {
  const values = listInput.value
    .split(/[,;]/)
    .map((value) => value.trim())
    .filter(Boolean);
  if (!values.length) return;
  const next = Array.from(new Set([...listItems.value, ...values]));
  emit('update', next.join(listDelimiter.value));
  listInput.value = '';
}

function removeListItem(index: number) {
  const next = listItems.value.filter((_, itemIndex) => itemIndex !== index);
  emit('update', next.join(listDelimiter.value));
}

const enumOptions = computed(() =>
  (props.field.options ?? []).map((option) => ({ label: option, value: option })),
);
</script>

<template>
  <div
    :data-field-key="field.key"
    class="grid gap-4 px-5 py-4 md:grid-cols-[minmax(0,250px)_minmax(0,1fr)] md:gap-6 xl:grid-cols-[minmax(0,330px)_minmax(0,1fr)] xl:gap-8"
    :class="error ? 'bg-blood/[0.04]' : ''"
  >
    <div class="min-w-0">
      <div class="flex flex-wrap items-center gap-2">
        <p class="text-[15px] font-medium leading-6 text-ink">
          {{ fieldLabel }}
        </p>
        <span v-if="field.advanced" class="rounded border border-line px-1.5 py-0.5 font-mono text-[12px] tracking-[0.02em] text-faint">
          {{ t('config.advancedBadge') }}
        </span>
        <InfoHint
          v-if="fieldDescription"
          :content="fieldDescription"
          :label="t('config.fieldHelp', { field: fieldLabel })"
        />
        <span v-if="dirty" class="h-1.5 w-1.5 rounded-full bg-blood" :title="t('config.unsavedChangeTitle')" />
      </div>
      <p class="mt-2 flex flex-wrap items-center gap-2 font-mono text-[13px] text-muted">
        <span class="text-faint">{{ field.key }}</span>
        <span v-if="field.unit" class="rounded bg-panel2 px-1.5 py-0.5 text-[12px] tracking-[0.02em]">
          {{ field.unit }}
        </span>
      </p>
    </div>

    <div class="min-w-0 max-w-[600px]">
      <!-- Boolean -->
      <div v-if="field.type === 'boolean'" class="flex min-h-11 items-center">
        <Toggle
          :model-value="Boolean(field.value)"
          :disabled="disabled"
          :aria-label="fieldLabel"
          @update:model-value="(value) => emit('update', value)"
        />
        <span class="ml-3 font-mono text-[13px] tracking-[0.02em]" :class="field.value ? 'text-lime' : 'text-muted'">
          {{ field.value ? t('config.enabledLabel') : t('config.disabledLabel') }}
        </span>
      </div>

      <!-- Number with range -->
      <div v-else-if="hasRange" class="space-y-2">
        <div class="flex items-center gap-2">
          <div class="w-36 shrink-0 sm:w-40">
            <Input
              :model-value="numericValue"
              type="number"
              :min="field.min"
              :max="field.max"
              :step="numberStep"
              :suffix="field.unit"
              :aria-label="fieldLabel"
              mono
              :disabled="disabled"
              @update:model-value="setNumber"
            />
          </div>
          <span class="font-mono text-[13px] text-muted">
            {{ field.min }} — {{ field.max }}{{ field.unit ? ` ${field.unit}` : '' }}
          </span>
        </div>
        <input
          type="range"
          :value="numericValue"
          :min="field.min"
          :max="field.max"
          :step="numberStep"
          :disabled="disabled"
          class="h-1.5 w-full cursor-pointer appearance-none rounded-full bg-line accent-orange disabled:cursor-not-allowed disabled:opacity-50"
          :aria-label="t('config.sliderAria', { label: fieldLabel })"
          @input="setNumber(($event.target as HTMLInputElement).value)"
        />
      </div>

      <!-- Enum -->
      <Select
        v-else-if="field.type === 'enum'"
        :model-value="String(field.value)"
        :options="enumOptions"
        :aria-label="fieldLabel"
        :disabled="disabled"
        @update:model-value="(value) => emit('update', value)"
      />

      <!-- List -->
      <div v-else-if="field.type === 'list'" class="inset-well p-2.5">
        <div v-if="listItems.length" class="mb-2 flex flex-wrap gap-1.5">
          <span
            v-for="(item, index) in listItems"
            :key="`${item}-${index}`"
            class="inline-flex max-w-full items-center gap-1.5 rounded border border-linehi/60 bg-panel2 px-2 py-1 font-mono text-[13px] text-ink"
          >
            <span class="truncate">{{ item }}</span>
            <button
              type="button"
              class="shrink-0 text-faint transition-colors hover:text-red-hi"
              :aria-label="t('config.removeItemAria', { item })"
              @click="removeListItem(index)"
            >
              <X :size="13" />
            </button>
          </span>
        </div>
        <div class="flex items-center gap-1.5">
          <input
            v-model="listInput"
            type="text"
            :disabled="disabled"
            :placeholder="t('config.addValuePlaceholder')"
            class="h-11 min-w-0 flex-1 rounded-md border border-line bg-panel px-3 font-mono text-[14px] text-ink outline-none placeholder:text-faint transition-colors focus:border-linehi"
            :aria-label="t('config.addValueAria', { label: fieldLabel })"
            @keydown.enter.prevent="addListItem"
            @keydown="(event) => { if (event.key === ',' || event.key === ';') { event.preventDefault(); addListItem(); } }"
          />
          <button
            type="button"
            class="flex h-11 w-11 shrink-0 items-center justify-center rounded-md border border-line bg-panel text-muted transition-colors hover:border-linehi hover:text-orange disabled:opacity-55"
            :disabled="disabled || !listInput.trim()"
            :aria-label="t('config.addListValue')"
            @click="addListItem"
          >
            <Plus :size="16" />
          </button>
        </div>
        <p class="mt-2 font-mono text-[12px] tracking-[0.02em] text-muted">
          {{ t('config.listDelimiter', { delimiter: listDelimiter === ';' ? t('config.delimiterSemicolon') : t('config.delimiterComma'), count: listItems.length }) }}
        </p>
      </div>

      <!-- Multiline -->
      <Textarea
        v-else-if="field.type === 'multiline'"
        :model-value="String(field.value)"
        :rows="4"
        :aria-label="fieldLabel"
        mono
        :disabled="disabled"
        @update:model-value="(value) => emit('update', value)"
      />

      <!-- Number without curated range -->
      <Input
        v-else-if="field.type === 'number'"
        :model-value="Number(field.value)"
        type="number"
        :min="field.min"
        :max="field.max"
        :suffix="field.unit"
        :aria-label="fieldLabel"
        mono
        :disabled="disabled"
        @update:model-value="setNumber"
      />

      <!-- String -->
      <Input
        v-else
        :model-value="String(field.value)"
        :type="isSecret ? 'password' : 'text'"
        :revealable="isSecret"
        :aria-label="fieldLabel"
        :disabled="disabled"
        @update:model-value="(value) => emit('update', value)"
      />

      <p v-if="error" class="mt-2 flex items-start gap-2 text-[13px] leading-relaxed text-blood-hi">
        <AlertCircle :size="15" class="mt-0.5 shrink-0" />
        {{ error }}
      </p>
    </div>
  </div>
</template>