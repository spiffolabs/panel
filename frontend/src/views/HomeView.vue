<script setup lang="ts">
import { onMounted } from 'vue';
import { useRouter } from 'vue-router';
import { useServersStore } from '@/stores/servers';
import SpiffoMark from '@/components/brand/SpiffoMark.vue';

const servers = useServersStore();
const router = useRouter();

onMounted(async () => {
  await servers.loadServers();
  if (servers.currentId) await router.replace(`/servers/${servers.currentId}/dashboard`);
  else await router.replace('/welcome');
});
</script>

<template>
  <div class="flex min-h-[60vh] items-center justify-center">
    <div class="flex flex-col items-center gap-3 text-faint">
      <SpiffoMark :size="42" class="animate-pulse" />
      <p class="font-mono text-[10px] uppercase tracking-[0.2em]">Finding your server</p>
    </div>
  </div>
</template>