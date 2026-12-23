<script setup lang="ts">
import { ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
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
const { t } = useI18n();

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
  if (creating.value) return;
  if (name.value.trim().length < 3) {
    error.value = t('createServer.nameError');
    return;
  }
  creating.value = true;
  error.value = '';
  try {
    const server = await servers.create({
      name: name.value.trim(),
      description: description.value.trim() || undefined,
    });
    ui.success(t('createServer.createdTitle'), t('createServer.createdMessage', { name: server.name }));
    emit('created', server);
    emit('close');
  } catch (err) {
    error.value = humanizeError(err, t('createServer.createError'));
  } finally {
    creating.value = false;
  }
}
</script>

<template>
  <Modal
    :open="open"
    :title="t('createServer.title')"
    :description="t('createServer.description')"
    size="sm"
    @close="emit('close')"
  >
    <div class="space-y-4">
      <Input
        v-model="name"
        :label="t('createServer.nameLabel')"
        :placeholder="t('createServer.namePlaceholder')"
        :error="error"
        data-autofocus
        required
        @keydown.enter.prevent="createServer"
      />
      <Textarea
        v-model="description"
        :label="t('createServer.descriptionLabel')"
        :placeholder="t('createServer.descriptionPlaceholder')"
        :rows="3"
      />
      <div class="rounded border border-line bg-elev px-3 py-2.5">
        <p class="font-mono text-[11px] tracking-[0.06em] text-faint">{{ t('createServer.createdWith') }}</p>
        <p class="mt-1 text-[11px] leading-relaxed text-muted">
          {{ t('createServer.defaults') }}
        </p>
      </div>
    </div>
    <template #footer>
      <Button variant="ghost" :disabled="creating" @click="emit('close')">{{ t('common.cancel') }}</Button>
      <Button variant="primary" :loading="creating" @click="createServer">{{ t('createServer.create') }}</Button>
    </template>
  </Modal>
</template>