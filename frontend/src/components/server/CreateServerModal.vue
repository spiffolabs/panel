<script setup lang="ts">
import { ref, watch } from 'vue';
import Modal from '@/components/ui/Modal.vue';
import Input from '@/components/ui/Input.vue';
import Textarea from '@/components/ui/Textarea.vue';
import Button from '@/components/ui/Button.vue';
import { useServersStore } from '@/stores/servers';
import { useUiStore } from '@/stores/ui';
import { humanizeError } from '@/lib/api';
import type { Server } from '@/types/api';

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ close: []; created: [server: Server] }>();

const servers = useServersStore();
const ui = useUiStore();

const name = ref('');
const description = ref('');
const error = ref('');
const creating = ref(false);

watch(
  () => props.open,
  (open) => {
    if (!open) return;
    name.value = '';
    description.value = '';
    error.value = '';
  },
  { immediate: true },
);

async function createServer() {
  if (name.value.trim().length < 3) {
    error.value = 'Give the server a name with at least 3 characters.';
    return;
  }
  creating.value = true;
  error.value = '';
  try {
    const server = await servers.create({
      name: name.value.trim(),
      description: description.value.trim() || undefined,
    });
    ui.success('Server created', `${server.name} is ready to configure.`);
    emit('created', server);
    emit('close');
  } catch (err) {
    error.value = humanizeError(err, 'Could not create the server.');
  } finally {
    creating.value = false;
  }
}
</script>

<template>
  <Modal
    :open="open"
    title="New server"
    description="Create the record now. Ports, limits and schedules can be tuned afterwards."
    size="sm"
    @close="emit('close')"
  >
    <div class="space-y-4">
      <Input
        v-model="name"
        label="Server name"
        placeholder="e.g. Louisville Lockdown"
        :error="error"
        data-autofocus
        required
        @keydown.enter.prevent="createServer"
      />
      <Textarea
        v-model="description"
        label="Description"
        placeholder="What kind of experience is this server for?"
        :rows="3"
      />
      <div class="rounded border border-line bg-elev px-3 py-2.5">
        <p class="font-mono text-[10px] uppercase tracking-wider text-faint">Created with</p>
        <p class="mt-1 text-[11px] leading-relaxed text-muted">
          2 CPU cores · 4 GB RAM · auto-backup armed. Tune it all after creation.
        </p>
      </div>
    </div>
    <template #footer>
      <Button variant="ghost" :disabled="creating" @click="emit('close')">Cancel</Button>
      <Button variant="primary" :loading="creating" @click="createServer">Create server</Button>
    </template>
  </Modal>
</template>