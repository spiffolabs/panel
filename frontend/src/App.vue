<script setup lang="ts">
import { RouterView } from 'vue-router';
import ToastHost from '@/components/ui/ToastHost.vue';
import ConfirmHost from '@/components/ui/ConfirmHost.vue';
import CommandPalette from '@/components/command/CommandPalette.vue';
</script>

<template>
  <RouterView />
  <CommandPalette />
  <ConfirmHost />
  <ToastHost />
</template>