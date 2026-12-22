<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { AlertTriangle, Loader2 } from 'lucide-vue-next';
import Modal from './Modal.vue';
import Button from './Button.vue';
import Input from './Input.vue';

const props = withDefaults(
  defineProps<{
    open: boolean;
    title: string;
    consequence: string;
    confirmLabel?: string;
    tone?: 'danger' | 'warning';
    requireText?: string;
    requireLabel?: string;
    loading?: boolean;
  }>(),
  { confirmLabel: undefined, tone: 'danger', loading: false },
);

const emit = defineEmits<{ confirm: []; cancel: [] }>();
const { t } = useI18n();
const typed = ref('');

const canConfirm = computed(() => {
  if (!props.requireText) return true;
  return typed.value.trim() === props.requireText;
});

const toneClasses = computed(() =>
  props.tone === 'danger'
    ? 'border-red/25 bg-red/[0.07] text-red'
    : 'border-amber/25 bg-amber/[0.07] text-amber',
);

watch(
  () => props.open,
  (open) => {
    if (open) typed.value = '';
  },
);

function cancel() {
  emit('cancel');
}
</script>

<template>
  <Modal :open="open" :title="title" size="sm" :close-on-backdrop="!loading" @close="cancel">
    <div class="rounded-md border p-3.5" :class="toneClasses">
      <div class="flex gap-2.5">
        <AlertTriangle :size="16" class="mt-0.5 shrink-0" />
        <p class="text-[12px] leading-relaxed text-ink/90">{{ consequence }}</p>
      </div>
    </div>
    <div v-if="requireText" class="mt-4">
      <Input
        v-model="typed"
        :label="requireLabel || t('ui.confirm.typeToConfirm', { text: requireText })"
        :placeholder="requireText"
        mono
        autocomplete="off"
        data-autofocus
        @keydown.enter="canConfirm && !loading && $emit('confirm')"
      />
    </div>
    <template #footer>
      <Button variant="ghost" :disabled="loading" @click="cancel">{{ t('common.cancel') }}</Button>
      <Button
        :variant="tone === 'danger' ? 'danger' : 'primary'"
        :disabled="!canConfirm || loading"
        :loading="loading"
        @click="$emit('confirm')"
      >
        {{ confirmLabel ?? t('ui.confirm.defaultConfirm') }}
      </Button>
    </template>
  </Modal>
</template>