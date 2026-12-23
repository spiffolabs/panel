<script setup lang="ts">
import { computed, ref } from 'vue';
import { useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { ArrowRight, Plus, Settings2 } from 'lucide-vue-next';
import SpiffoMark from '@/components/brand/SpiffoMark.vue';
import Button from '@/components/ui/Button.vue';
import Badge from '@/components/ui/Badge.vue';
import CreateServerModal from '@/components/server/CreateServerModal.vue';
import { useAuthStore } from '@/stores/auth';
import type { Server } from '@/types/api';

const router = useRouter();
const { t } = useI18n();
const auth = useAuthStore();
const createOpen = ref(false);
const runtime = computed(() => auth.health?.runtime?.toUpperCase() ?? t('setup.runtimeUnknown'));

function onCreated(server: Server) {
  void router.push(`/servers/${server.id}/dashboard`);
}
</script>

<template>
  <div class="flex min-h-[calc(100vh-9rem)] items-center justify-center py-10">
    <section class="operational-header relative w-full max-w-xl overflow-hidden p-7 text-center sm:p-10">
      <span class="absolute inset-x-0 top-0 h-[3px] bg-blood" aria-hidden="true" />
      <div class="pointer-events-none absolute inset-x-0 top-0 h-40 blood-hatch opacity-40" aria-hidden="true" />
      <div class="relative mb-5 flex justify-center">
        <SpiffoMark :size="72" />
      </div>
      <Badge tone="cyan">{{ t('welcome.runtimeReady', { runtime }) }}</Badge>
      <h1 class="relative mt-5 text-[30px] font-semibold leading-tight tracking-[-0.025em] text-ink sm:text-[34px]">
        {{ t('welcome.headingLine1') }}
        <span class="block text-blood-hi">{{ t('welcome.headingLine2') }}</span>
      </h1>
      <p class="relative mx-auto mt-4 max-w-md text-[15px] leading-relaxed text-muted">
        {{ t('welcome.description') }}
      </p>

      <div class="relative mt-7 flex flex-col items-center justify-center gap-3 sm:flex-row">
        <Button variant="primary" size="lg" @click="createOpen = true">
          <template #icon><Plus :size="17" /></template>
          {{ t('welcome.createFirstServer') }}
          <template #trailing><ArrowRight :size="17" /></template>
        </Button>
        <Button variant="outline" size="lg" @click="router.push('/system')">
          <template #icon><Settings2 :size="16" /></template>
          {{ t('welcome.systemDiagnostics') }}
        </Button>
      </div>

      <p class="relative mt-5 font-mono text-[12px] text-faint">{{ t('welcome.noAutoStart') }}</p>
    </section>

    <CreateServerModal :open="createOpen" @close="createOpen = false" @created="onCreated" />
  </div>
</template>
