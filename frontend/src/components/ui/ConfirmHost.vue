<script setup lang="ts">
import { computed } from 'vue';
import { useUiStore } from '@/stores/ui';
import ConfirmDialog from './ConfirmDialog.vue';

const ui = useUiStore();
const state = computed(() => ui.confirmState);
</script>

<template>
  <ConfirmDialog
    v-if="state"
    :open="state.open"
    :title="state.title"
    :consequence="state.consequence"
    :confirm-label="state.confirmLabel"
    :tone="state.tone"
    :require-text="state.requireText"
    :require-label="state.requireLabel"
    :loading="state.loading"
    @cancel="ui.resolveConfirm(false)"
    @confirm="ui.resolveConfirm(true)"
  />
</template>