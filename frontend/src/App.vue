<script setup lang="ts">
import { watchEffect } from 'vue';
import { RouterView, useRoute } from 'vue-router';
import { useI18n } from 'vue-i18n';
import ToastHost from '@/components/ui/ToastHost.vue';
import ConfirmHost from '@/components/ui/ConfirmHost.vue';
import CommandPalette from '@/components/command/CommandPalette.vue';
import { useAuthStore } from '@/stores/auth';

const route = useRoute();
const auth = useAuthStore();
const { t, locale } = useI18n();

watchEffect(() => {
  // Read locale so the title reacts to language switches.
  void locale.value;
  const key = route.meta.titleKey;
  const pageTitle = key ? t(key as never) : t('app.panel');
  const panelName = auth.panelName || t('app.spiffoPanel');
  document.title = t('app.documentTitle', { title: pageTitle, panel: panelName });
});
</script>

<template>
  <RouterView />
  <CommandPalette />
  <ConfirmHost />
  <ToastHost />
</template>
