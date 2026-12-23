<script setup lang="ts">
import { computed } from 'vue';
import { RouterLink } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { ArrowLeft, Terminal } from 'lucide-vue-next';
import SpiffoMark from '@/components/brand/SpiffoMark.vue';
import { useServersStore } from '@/stores/servers';

const servers = useServersStore();
const { t } = useI18n();
const dashboardPath = computed(() =>
  servers.currentId ? `/servers/${servers.currentId}/dashboard` : '/system',
);
const consolePath = computed(() =>
  servers.currentId ? `/servers/${servers.currentId}/console` : '/system',
);
</script>

<template>
  <div class="flex min-h-[calc(100vh-11rem)] items-center justify-center py-10">
    <div class="w-full max-w-md text-center">
      <div class="relative inline-flex items-center justify-center">
        <p class="select-none text-[96px] font-bold leading-none tracking-[-0.04em] text-line">
          404
        </p>
        <SpiffoMark :size="72" class="absolute" aria-hidden="true" />
      </div>

      <span class="section-marker mb-4 block" aria-hidden="true" />
      <h1 class="mt-2 text-[28px] font-semibold tracking-[-0.02em] text-ink sm:text-[32px]">
        {{ t('notFound.heading') }}
      </h1>
      <p class="mx-auto mt-3 max-w-md text-[15px] leading-relaxed text-muted">
        {{ t('notFound.description') }}
      </p>

      <div class="mt-6 flex flex-col items-center justify-center gap-2 sm:flex-row">
        <RouterLink
          :to="dashboardPath"
          class="inline-flex h-11 items-center justify-center gap-2 rounded-md border border-orange bg-[#b64d2b] px-5 text-[14px] font-medium text-on-accent transition-colors duration-150 hover:bg-[#a84422]"
        >
          <ArrowLeft :size="16" />
          {{ t('notFound.returnDashboard') }}
        </RouterLink>
        <RouterLink
          :to="consolePath"
          class="inline-flex h-11 items-center justify-center gap-2 rounded-md border border-linehi bg-panel2 px-5 text-[14px] font-medium text-ink transition-colors duration-150 hover:bg-line/40"
        >
          <Terminal :size="16" />
          {{ t('notFound.openConsole') }}
        </RouterLink>
      </div>
    </div>
  </div>
</template>
