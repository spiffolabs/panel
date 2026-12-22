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
    <section class="w-full max-w-lg rounded-xl border border-line bg-panel p-7 text-center shadow-card sm:p-9">
      <div class="mb-5 flex justify-center">
        <SpiffoMark :size="64" />
      </div>
      <Badge tone="cyan">{{ t('welcome.runtimeReady', { runtime }) }}</Badge>
      <h1 class="mt-4 text-[28px] font-semibold leading-tight tracking-[-0.02em] text-ink">
        {{ t('welcome.headingLine1') }}
        <span class="block text-orange-hi">{{ t('welcome.headingLine2') }}</span>
      </h1>
      <p class="mx-auto mt-3 max-w-md text-[12.5px] leading-relaxed text-muted">
        {{ t('welcome.description') }}
      </p>

      <div class="mt-6 flex flex-col items-center justify-center gap-2 sm:flex-row">
        <Button variant="primary" size="lg" @click="createOpen = true">
          <template #icon><Plus :size="15" /></template>
          {{ t('welcome.createFirstServer') }}
          <template #trailing><ArrowRight :size="15" /></template>
        </Button>
        <Button variant="outline" size="lg" @click="router.push('/system')">
          <template #icon><Settings2 :size="14" /></template>
          {{ t('welcome.systemDiagnostics') }}
        </Button>
      </div>

      <p class="mt-4 text-[11px] text-faint">{{ t('welcome.noAutoStart') }}</p>
    </section>

    <CreateServerModal :open="createOpen" @close="createOpen = false" @created="onCreated" />
  </div>
</template>
