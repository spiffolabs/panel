<script setup lang="ts">
import { computed, ref } from 'vue';
import { useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import {
  ArrowRight,
  Boxes,
  Plus,
  ServerCog,
  Settings2,
  ShieldCheck,
  Terminal,
} from 'lucide-vue-next';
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
  <div class="relative flex min-h-[calc(100vh-9.5rem)] items-center overflow-hidden rounded-xl border border-line bg-panel/60 px-5 py-10 shadow-card sm:px-8 lg:px-12">
    <div class="pointer-events-none absolute inset-0 halftone opacity-[0.14]" aria-hidden="true" />
    <div
      class="pointer-events-none absolute inset-0"
      style="background: radial-gradient(ellipse 60% 70% at 80% 10%, rgba(255,107,44,0.07), transparent 65%), radial-gradient(ellipse 50% 60% at 15% 90%, rgba(184,243,74,0.035), transparent 65%)"
      aria-hidden="true"
    />
    <SpiffoMark :size="520" class="pointer-events-none absolute -bottom-48 -right-24 opacity-[0.04]" aria-hidden="true" />

    <div class="relative grid w-full items-center gap-10 lg:grid-cols-[1.15fr_0.85fr] lg:gap-14">
      <section>
        <div class="mb-4 flex flex-wrap items-center gap-2">
          <span class="eyebrow flex items-center gap-2 text-orange/90">
            <span class="h-px w-6 bg-orange" />
            {{ t('welcome.freshPanel') }}
          </span>
          <Badge tone="cyan">{{ t('welcome.runtimeReady', { runtime }) }}</Badge>
        </div>
        <h1 class="max-w-2xl text-[clamp(2.5rem,5vw,4.2rem)] font-semibold leading-[0.98] tracking-[-0.045em] text-ink">
          {{ t('welcome.headingLine1') }}<br />
          <span class="text-orange">{{ t('welcome.headingLine2') }}</span>
        </h1>
        <p class="mt-4 max-w-lg text-[13px] leading-relaxed text-muted">
          {{ t('welcome.description') }}
        </p>

        <div class="mt-7 flex flex-wrap items-center gap-2">
          <Button variant="primary" size="lg" @click="createOpen = true">
            <template #icon><Plus :size="15" /></template>
            {{ t('welcome.createFirstServer') }}
            <template #trailing><ArrowRight :size="15" /></template>
          </Button>
          <Button variant="secondary" size="lg" @click="router.push('/system')">
            <template #icon><Settings2 :size="14" /></template>
            {{ t('welcome.systemDiagnostics') }}
          </Button>
        </div>

        <p class="mt-4 flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-[0.14em] text-faint">
          <ShieldCheck :size="10" class="text-lime" />
          {{ t('welcome.noAutoStart') }}
        </p>

        <ol class="mt-9 grid max-w-xl gap-3 sm:grid-cols-3">
          <li class="rounded border border-line bg-elev/70 p-3">
            <span class="font-mono text-[9px] text-orange">01</span>
            <p class="mt-1 flex items-center gap-1.5 text-[11.5px] font-medium text-ink">
              <ServerCog :size="12" class="text-muted" />
              {{ t('welcome.step1Title') }}
            </p>
            <p class="mt-1 text-[10px] leading-relaxed text-faint">{{ t('welcome.step1Description') }}</p>
          </li>
          <li class="rounded border border-line bg-elev/70 p-3">
            <span class="font-mono text-[9px] text-orange">02</span>
            <p class="mt-1 flex items-center gap-1.5 text-[11.5px] font-medium text-ink">
              <Boxes :size="12" class="text-muted" />
              {{ t('welcome.step2Title') }}
            </p>
            <p class="mt-1 text-[10px] leading-relaxed text-faint">{{ t('welcome.step2Description') }}</p>
          </li>
          <li class="rounded border border-line bg-elev/70 p-3">
            <span class="font-mono text-[9px] text-orange">03</span>
            <p class="mt-1 flex items-center gap-1.5 text-[11.5px] font-medium text-ink">
              <Terminal :size="12" class="text-muted" />
              {{ t('welcome.step3Title') }}
            </p>
            <p class="mt-1 text-[10px] leading-relaxed text-faint">{{ t('welcome.step3Description') }}</p>
          </li>
        </ol>
      </section>

      <section class="relative">
        <div class="overflow-hidden rounded-lg border border-linehi bg-[#0b110e] shadow-lift">
          <div class="flex items-center justify-between border-b border-line bg-elev/80 px-3 py-2">
            <div class="flex items-center gap-2">
              <span class="flex gap-1">
                <span class="h-2 w-2 rounded-full bg-orange/70" />
                <span class="h-2 w-2 rounded-full bg-amber/50" />
                <span class="h-2 w-2 rounded-full bg-lime/50" />
              </span>
              <span class="font-mono text-[9px] uppercase tracking-wider text-faint">spiffo://servers</span>
            </div>
            <span class="font-mono text-[8px] uppercase tracking-widest text-faint">{{ t('welcome.terminalRecords') }}</span>
          </div>
          <div class="space-y-3 p-4 font-mono text-[11px] leading-relaxed">
            <p class="text-faint">$ spiffo servers list</p>
            <p class="text-muted">{{ t('welcome.terminalNoServers') }}</p>
            <div class="rounded border border-dashed border-linehi/70 px-3 py-4 text-center">
              <ServerCog :size="20" class="mx-auto mb-2 text-faint" :stroke-width="1.4" />
              <p class="text-[10px] text-faint">{{ t('welcome.terminalEmptyHint') }}</p>
            </div>
            <p class="text-faint">$ spiffo servers create --name &lt;name&gt;</p>
            <p class="flex items-center gap-1.5 text-lime">
              <span class="h-1.5 w-1.5 animate-pulse rounded-full bg-lime" />
              {{ t('welcome.terminalReady') }}
            </p>
          </div>
          <div class="flex items-center justify-between border-t border-line bg-elev/50 px-3 py-2 font-mono text-[8px] uppercase tracking-wider text-faint">
            <span>{{ t('welcome.terminalFooter') }}</span>
            <span>v{{ auth.health?.version ?? '0.1.0' }}</span>
          </div>
        </div>
      </section>
    </div>

    <CreateServerModal :open="createOpen" @close="createOpen = false" @created="onCreated" />
  </div>
</template>