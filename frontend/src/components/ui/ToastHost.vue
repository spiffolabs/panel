<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import { useUiStore } from '@/stores/ui';
import ToastCard from './ToastCard.vue';

const ui = useUiStore();
const { t } = useI18n();
</script>

<template>
  <Teleport to="body">
    <div
      class="pointer-events-none fixed inset-x-3 z-[110] flex flex-col gap-2.5 transition-[bottom] duration-200 sm:inset-x-auto sm:right-5 sm:w-[400px]"
      :class="ui.bottomActionBar ? 'bottom-36 sm:bottom-28' : 'bottom-3 sm:bottom-5'"
      aria-live="polite"
      :aria-label="t('ui.toastHost.label')"
    >
      <TransitionGroup
        enter-active-class="transition duration-[180ms] ease-standard"
        enter-from-class="translate-y-2 opacity-0"
        leave-active-class="transition duration-[120ms] ease-exit"
        leave-to-class="translate-x-4 opacity-0"
        move-class="transition duration-[180ms] ease-standard"
      >
        <ToastCard
          v-for="toast in ui.toasts"
          :key="toast.id"
          :toast="toast"
          @dismiss="ui.dismiss"
        />
      </TransitionGroup>
    </div>
  </Teleport>
</template>