<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import Modal from '@/components/ui/Modal.vue';
import Input from '@/components/ui/Input.vue';
import Textarea from '@/components/ui/Textarea.vue';
import { AlertCircle } from 'lucide-vue-next';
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
const cpuCores = ref<number | string>(2);
const memoryMb = ref<number | string>(4096);
const diskGb = ref<number | string>(20);
const nameError = ref('');
const resourcesError = ref('');
const formError = ref('');
const creating = ref(false);

const memoryGbHint = computed(() => {
  const memory = Number(memoryMb.value);
  if (!Number.isFinite(memory) || memory <= 0) return undefined;
  const gb = memory / 1024;
  return `${Number.isInteger(gb) ? gb : gb.toFixed(1)} ${t('units.gb')}`;
});

watch(
  () => props.open,
  (open) => {
    if (!open) return;
    name.value = '';
    description.value = '';
    cpuCores.value = 2;
    memoryMb.value = 4096;
    diskGb.value = 20;
    nameError.value = '';
    resourcesError.value = '';
    formError.value = '';
  },
  { immediate: true },
);

async function createServer() {
  if (creating.value) return;
  nameError.value = '';
  resourcesError.value = '';
  formError.value = '';
  if (name.value.trim().length < 3) {
    nameError.value = t('createServer.nameError');
    return;
  }
  const cpu = Number(cpuCores.value);
  const memory = Number(memoryMb.value);
  const disk = Number(diskGb.value);
  if (
    !Number.isFinite(cpu) || cpu < 0.25 || cpu > 64 ||
    !Number.isFinite(memory) || memory < 512 || memory > 131072 || !Number.isInteger(memory) ||
    !Number.isFinite(disk) || disk < 1 || disk > 4096 || !Number.isInteger(disk)
  ) {
    resourcesError.value = t('createServer.resourcesError');
    return;
  }
  creating.value = true;
  try {
    const server = await servers.create({
      name: name.value.trim(),
      description: description.value.trim() || undefined,
      resources: { cpuCores: cpu, memoryMb: memory, diskGb: disk },
    });
    ui.success(t('createServer.createdTitle'), t('createServer.createdMessage', { name: server.name }));
    emit('created', server);
    emit('close');
  } catch (err) {
    formError.value = humanizeError(err, t('createServer.createError'));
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
    size="md"
    @close="emit('close')"
  >
    <div class="space-y-4">
      <div
        v-if="formError"
        class="incident-band relative flex animate-incident-in items-start gap-2.5 py-3 pl-5 pr-4 text-[13px] leading-relaxed text-blood-hi"
        role="alert"
      >
        <span class="control-rail control-rail-blood" aria-hidden="true" />
        <AlertCircle :size="16" class="mt-0.5 shrink-0" />
        <span>{{ formError }}</span>
      </div>
      <Input
        v-model="name"
        :label="t('createServer.nameLabel')"
        :placeholder="t('createServer.namePlaceholder')"
        :error="nameError"
        data-autofocus
        required
        @keydown.enter.prevent="createServer"
      />
      <Textarea
        v-model="description"
        :label="t('createServer.descriptionLabel')"
        :placeholder="t('createServer.descriptionPlaceholder')"
        :rows="2"
      />
      <div>
        <div class="grid gap-3 sm:grid-cols-3">
          <Input
            v-model="cpuCores"
            :label="t('createServer.cpuCoresLabel')"
            type="number"
            :min="0.25"
            :max="64"
            :step="0.25"
            :suffix="t('units.cores')"
            mono
          />
          <Input
            v-model="memoryMb"
            :label="t('createServer.memoryLabel')"
            type="number"
            :min="512"
            :max="131072"
            :step="256"
            :suffix="t('units.mb')"
            :hint="memoryGbHint"
            mono
          />
          <Input
            v-model="diskGb"
            :label="t('createServer.diskLabel')"
            type="number"
            :min="1"
            :max="4096"
            :step="1"
            :suffix="t('units.gb')"
            mono
          />
        </div>
        <p
          v-if="resourcesError"
          class="mt-2.5 flex items-start gap-2 text-[13px] leading-relaxed text-blood-hi"
          role="alert"
        >
          <AlertCircle :size="15" class="mt-0.5 shrink-0" />
          {{ resourcesError }}
        </p>
      </div>
      <div class="inset-well px-3.5 py-3">
        <p class="text-[13px] leading-relaxed text-muted">{{ t('createServer.resourcesNote') }}</p>
      </div>
    </div>
    <template #footer>
      <Button variant="ghost" :disabled="creating" @click="emit('close')">{{ t('common.cancel') }}</Button>
      <Button variant="primary" :loading="creating" @click="createServer">{{ t('createServer.create') }}</Button>
    </template>
  </Modal>
</template>
