<script setup lang="ts">
import { computed } from 'vue';
import { RouterLink } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { ArrowLeft, ArrowRight, Terminal } from 'lucide-vue-next';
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
  <div class="relative flex min-h-[calc(100vh-11rem)] items-center justify-center overflow-hidden py-10">
    <div class="pointer-events-none absolute inset-0 halftone opacity-20" aria-hidden="true" />
    <div
      class="pointer-events-none absolute left-1/2 top-1/2 h-[420px] w-[420px] -translate-x-1/2 -translate-y-1/2 rounded-full"
      style="background: radial-gradient(circle, rgba(255,80,98,0.06), transparent 65%)"
      aria-hidden="true"
    />
    <div class="pointer-events-none absolute left-0 top-14 right-0 h-px bg-gradient-to-r from-transparent via-red/20 to-transparent" />

    <div class="relative w-full max-w-2xl text-center">
      <div class="mb-4 flex justify-center">
        <span class="inline-flex items-center gap-2 rounded border border-red/25 bg-red/[0.06] px-2.5 py-1 font-mono text-[9px] uppercase tracking-[0.18em] text-red">
          <span class="h-1 w-1 animate-pulse-dot rounded-full bg-red" />
          {{ t('notFound.edgeBadge') }}
        </span>
      </div>

      <div class="relative inline-block">
        <p class="select-none text-[clamp(6rem,20vw,12rem)] font-bold leading-none tracking-[-0.08em] text-[#1a2420]">
          404
        </p>
        <SpiffoMark
          :size="112"
          class="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-[46%] drop-shadow-[0_0_28px_rgba(255,107,44,0.25)]"
          aria-hidden="true"
        />
        <div class="absolute -right-3 top-2 rotate-6 border border-red/40 bg-[#120e0e] px-2 py-1 font-mono text-[9px] uppercase tracking-[0.2em] text-red sm:-right-10">
          {{ t('notFound.keepOut') }}
        </div>
      </div>

      <h1 class="mt-1 text-[28px] font-semibold tracking-[-0.03em] text-ink sm:text-[34px]">
        {{ t('notFound.heading') }}
      </h1>
      <p class="mx-auto mt-2.5 max-w-md text-[12.5px] leading-relaxed text-muted">
        {{ t('notFound.description') }}
      </p>

      <div class="mt-7 flex flex-col items-center justify-center gap-2 sm:flex-row">
        <RouterLink
          :to="dashboardPath"
          class="inline-flex h-9 items-center justify-center gap-2 rounded-md border border-orange bg-orange px-4 text-[13px] font-medium text-[#160a04] shadow-glow transition-colors hover:bg-orange-hi"
        >
          <ArrowLeft :size="14" />
          {{ t('notFound.returnDashboard') }}
        </RouterLink>
        <RouterLink
          :to="consolePath"
          class="inline-flex h-9 items-center justify-center gap-2 rounded-md border border-linehi bg-panel2 px-4 text-[13px] font-medium text-ink transition-colors hover:bg-[#1c2a23]"
        >
          <Terminal :size="14" />
          {{ t('notFound.openConsole') }}
        </RouterLink>
      </div>

      <p class="mt-7 font-mono text-[9px] uppercase tracking-[0.2em] text-faint">
        {{ t('notFound.footer') }}
        <span class="mx-2 text-linehi">/</span>
        <RouterLink to="/system" class="text-muted transition-colors hover:text-ink">
          {{ t('notFound.systemStatus') }}
          <ArrowRight :size="9" class="ml-0.5 inline" />
        </RouterLink>
      </p>
    </div>
  </div>
</template>