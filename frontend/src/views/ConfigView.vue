<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch, type Component } from 'vue';
import { onBeforeRouteLeave, useRoute } from 'vue-router';
import { useI18n } from 'vue-i18n';
import {
  AlertTriangle,
  Boxes,
  Car,
  CheckCircle2,
  ChevronRight,
  Clock,
  CloudRain,
  Code2,
  Copy,
  Crosshair,
  FileCode2,
  FlaskConical,
  Layers,
  MessageSquare,
  Package,
  RefreshCw,
  RotateCw,
  Save,
  Search,
  Shield,
  Skull,
  Sprout,
  Terminal,
  Users,
  Wifi,
  X,
  XCircle,
} from 'lucide-vue-next';
import PageHeader from '@/components/ui/PageHeader.vue';
import Tabs from '@/components/ui/Tabs.vue';
import type { TabItem } from '@/components/ui/types';
import Button from '@/components/ui/Button.vue';
import IconButton from '@/components/ui/IconButton.vue';
import Panel from '@/components/ui/Panel.vue';
import Toggle from '@/components/ui/Toggle.vue';
import Skeleton from '@/components/ui/Skeleton.vue';
import Badge from '@/components/ui/Badge.vue';
import CopyButton from '@/components/ui/CopyButton.vue';
import EmptyState from '@/components/ui/EmptyState.vue';
import ConfigFieldRow from '@/components/config/ConfigFieldRow.vue';
import CodeEditor from '@/components/config/CodeEditor.vue';
import { api, humanizeError } from '@/lib/api';
import { localizeConfigField } from '@/lib/configLabels';
import { useServersStore } from '@/stores/servers';
import { useUiStore } from '@/stores/ui';
import { useEventsStore } from '@/stores/events';
import type { ConfigField, ConfigFile, ConfigResponse, ConfigValue } from '@/types/api';

const route = useRoute();
const servers = useServersStore();
const ui = useUiStore();
const events = useEventsStore();
const { t, locale } = useI18n();

const serverId = computed(() => String(route.params.id ?? ''));
const server = computed(() => servers.current);

const activeTab = ref('ini');
const showAdvanced = ref(false);
const searchTerm = ref('');
const selectedCategory = ref('all');
const iniFields = ref<ConfigField[]>([]);
const sandboxFields = ref<ConfigField[]>([]);
const initialIni = ref<Record<string, ConfigValue>>({});
const initialSandbox = ref<Record<string, ConfigValue>>({});
const restartRequired = ref(false);
const preset = ref<string | null>(null);
const iniPath = ref('');
const sandboxPath = ref('');
const loading = ref(true);
const reloading = ref(false);
const error = ref('');
const errors = ref<Record<string, string>>({});
const validating = ref(false);
const savingMode = ref<'save' | 'restart' | null>(null);
const restartingNow = ref(false);
const applied = ref(false);
let tabSwitching = false;

const rawFile = ref<'ini' | 'sandbox'>('ini');
const rawDrafts = reactive({
  ini: { content: '', initial: '', loaded: false, loading: false, error: '' },
  sandbox: { content: '', initial: '', loaded: false, loading: false, error: '' },
});
const savingRaw = ref(false);

let validationTimer: number | undefined;
let restartReloadTimer: number | undefined;
let validationToken = 0;
let applyingConfig = false;

const configTabs = computed<TabItem[]>(() => [
  { value: 'ini', label: t('config.tabIni'), count: iniFields.value.length, icon: FileCode2 },
  { value: 'sandbox', label: t('config.tabSandbox'), count: sandboxFields.value.length, icon: FlaskConical },
  { value: 'raw', label: t('config.tabRaw'), icon: Code2 },
]);

const currentFields = computed(() =>
  activeTab.value === 'sandbox' ? sandboxFields.value : iniFields.value,
);
const currentInitial = computed(() =>
  activeTab.value === 'sandbox' ? initialSandbox.value : initialIni.value,
);
const currentFile = computed(() =>
  activeTab.value === 'sandbox'
    ? { path: sandboxPath.value, label: 'SandboxVars.lua', kind: 'sandbox' as const }
    : { path: iniPath.value, label: 'Server INI', kind: 'ini' as const },
);

function diff(fields: ConfigField[], initial: Record<string, ConfigValue>): Record<string, ConfigValue> {
  const changes: Record<string, ConfigValue> = {};
  for (const field of fields) {
    if (field.value !== initial[field.key]) changes[field.key] = field.value;
  }
  return changes;
}

const iniChanges = computed(() => diff(iniFields.value, initialIni.value));
const sandboxChanges = computed(() => diff(sandboxFields.value, initialSandbox.value));
const changeCount = computed(
  () => Object.keys(iniChanges.value).length + Object.keys(sandboxChanges.value).length,
);
const hasChanges = computed(() => changeCount.value > 0);
const activeDirtyKeys = computed(() => new Set(Object.keys(diff(currentFields.value, currentInitial.value))));
const errorCount = computed(() => Object.keys(errors.value).length);

const categoryMeta: Record<string, { icon: Component }> = {
  Network: { icon: Wifi },
  RCON: { icon: Terminal },
  Players: { icon: Users },
  PvP: { icon: Crosshair },
  Chat: { icon: MessageSquare },
  Safety: { icon: Shield },
  Zombies: { icon: Skull },
  Loot: { icon: Package },
  Time: { icon: Clock },
  Weather: { icon: CloudRain },
  Farming: { icon: Sprout },
  Combat: { icon: Crosshair },
  Vehicles: { icon: Car },
  Other: { icon: Boxes },
};

function categoryLabel(name: string): string {
  return categoryMeta[name] ? t(`config.categories.${name}.label` as never) : name;
}

function categoryDescription(name: string): string {
  return categoryMeta[name]
    ? t(`config.categories.${name}.description` as never)
    : t('config.discoveredCategoryDescription');
}

const categoryOrder = [
  'Network',
  'RCON',
  'Players',
  'PvP',
  'Chat',
  'Safety',
  'Zombies',
  'Loot',
  'Time',
  'Weather',
  'Farming',
  'Combat',
  'Vehicles',
  'Other',
];

function categoryRank(category: string): number {
  const index = categoryOrder.indexOf(category);
  return index === -1 ? 999 : index;
}

const term = computed(() => searchTerm.value.trim().toLowerCase());

const searchMatchedFields = computed(() =>
  currentFields.value.filter((field) => {
    if (!term.value) return true;
    const localized = localizeConfigField(field, locale.value, currentFile.value.kind);
    return (
      localized.label.toLowerCase().includes(term.value) ||
      field.key.toLowerCase().includes(term.value) ||
      localized.description.toLowerCase().includes(term.value) ||
      field.category.toLowerCase().includes(term.value)
    );
  }),
);

const visibleBaseFields = computed(() =>
  searchMatchedFields.value.filter(
    (field) => !field.advanced || showAdvanced.value || Boolean(term.value),
  ),
);

const categories = computed(() => {
  const map = new Map<string, number>();
  for (const field of visibleBaseFields.value) {
    map.set(field.category, (map.get(field.category) ?? 0) + 1);
  }
  return [...map.entries()]
    .map(([name, count]) => ({
      name,
      label: categoryLabel(name),
      count,
      icon: categoryMeta[name]?.icon ?? Layers,
      description: categoryDescription(name),
    }))
    .sort((a, b) => categoryRank(a.name) - categoryRank(b.name) || a.name.localeCompare(b.name));
});

const visibleFields = computed(() =>
  selectedCategory.value === 'all'
    ? visibleBaseFields.value
    : visibleBaseFields.value.filter((field) => field.category === selectedCategory.value),
);

const groupedFields = computed(() => {
  const map = new Map<string, ConfigField[]>();
  for (const field of visibleFields.value) {
    const list = map.get(field.category) ?? [];
    list.push(field);
    map.set(field.category, list);
  }
  return [...map.entries()]
    .map(([name, fields]) => ({
      name,
      label: categoryLabel(name),
      fields,
      icon: categoryMeta[name]?.icon ?? Layers,
      description: categoryDescription(name),
    }))
    .sort((a, b) => categoryRank(a.name) - categoryRank(b.name) || a.name.localeCompare(b.name));
});

const hiddenAdvancedCount = computed(
  () =>
    currentFields.value.filter((field) => field.advanced && !visibleBaseFields.value.includes(field)).length,
);

const selectedCategoryLabel = computed(() =>
  selectedCategory.value === 'all' ? t('config.selectedAll') : categoryLabel(selectedCategory.value),
);

const iniFileName = computed(() => `${server.value?.game.serverName || 'servertest'}.ini`);
const sandboxFileName = computed(() => `${server.value?.game.serverName || 'servertest'}_SandboxVars.lua`);
const rawFileName = computed(() => (rawFile.value === 'ini' ? iniFileName.value : sandboxFileName.value));

const serverRunning = computed(() => server.value?.status === 'running');

const rawDraft = computed(() => rawDrafts[rawFile.value]);
const rawContent = computed({
  get: () => rawDrafts[rawFile.value].content,
  set: (value: string) => {
    rawDrafts[rawFile.value].content = value;
  },
});
const rawDirty = computed(() => rawDraft.value.content !== rawDraft.value.initial);
const rawAnyDirty = computed(
  () =>
    rawDrafts.ini.content !== rawDrafts.ini.initial ||
    rawDrafts.sandbox.content !== rawDrafts.sandbox.initial,
);
const rawDirtyLabel = computed(() => {
  const files: string[] = [];
  if (rawDrafts.ini.content !== rawDrafts.ini.initial) files.push(iniFileName.value);
  if (rawDrafts.sandbox.content !== rawDrafts.sandbox.initial) files.push(sandboxFileName.value);
  return files.join(', ') || rawFileName.value;
});

function ensureFields(file: ConfigFile): ConfigField[] {
  const fields = file.fields.map((field) => ({ ...field }));
  const known = new Set(fields.map((field) => field.key));
  for (const [key, value] of Object.entries(file.values)) {
    if (known.has(key)) continue;
    fields.push({
      key,
      label: key,
      type:
        typeof value === 'boolean'
          ? 'boolean'
          : typeof value === 'number'
            ? 'number'
            : String(value).includes('\n')
              ? 'multiline'
              : 'string',
      value,
      category: 'Other',
      description: t('config.discoveredDescription'),
      advanced: true,
    });
  }
  return fields;
}

function applyConfig(config: ConfigResponse) {
  window.clearTimeout(validationTimer);
  validationToken += 1;
  validating.value = false;
  applyingConfig = true;
  iniFields.value = ensureFields(config.ini);
  sandboxFields.value = ensureFields(config.sandbox);
  initialIni.value = Object.fromEntries(iniFields.value.map((field) => [field.key, field.value]));
  initialSandbox.value = Object.fromEntries(sandboxFields.value.map((field) => [field.key, field.value]));
  iniPath.value = config.ini.path;
  sandboxPath.value = config.sandbox.path;
  preset.value = config.preset;
  restartRequired.value = config.restartRequired;
  errors.value = {};
  applied.value = true;
  void nextTick(() => {
    applyingConfig = false;
  });
}

async function loadConfig(quiet = false): Promise<boolean> {
  if (quiet) reloading.value = true;
  else loading.value = true;
  error.value = '';
  try {
    const config = await api.config(serverId.value);
    applyConfig(config);
    return true;
  } catch (err) {
    error.value = humanizeError(err, t('config.loadError'));
    return false;
  } finally {
    loading.value = false;
    reloading.value = false;
  }
}

function setFieldValue(field: ConfigField, value: ConfigValue) {
  field.value = value;
  if (errors.value[field.key]) {
    const next = { ...errors.value };
    delete next[field.key];
    errors.value = next;
  }
}

function valuesOf(fields: ConfigField[]): Record<string, ConfigValue> {
  return Object.fromEntries(fields.map((field) => [field.key, field.value]));
}

async function validateNow(notify = false): Promise<boolean> {
  const token = ++validationToken;
  validating.value = true;
  try {
    const result = await api.validateConfig(serverId.value, {
      ini: valuesOf(iniFields.value),
      sandbox: valuesOf(sandboxFields.value),
    });
    if (token !== validationToken) return false;
    errors.value = Object.fromEntries(result.errors.map((entry) => [entry.field, entry.message]));
    if (!result.valid && notify) {
      ui.warning(t('config.checkConfigTitle'), t('config.checkConfigMessage', { count: result.errors.length }, result.errors.length));
    }
    return result.valid;
  } catch (err) {
    if (notify) ui.error(t('config.validateError'), humanizeError(err));
    return false;
  } finally {
    if (token === validationToken) validating.value = false;
  }
}

function scheduleValidation() {
  window.clearTimeout(validationTimer);
  if (!hasChanges.value) {
    errors.value = {};
    return;
  }
  validationTimer = window.setTimeout(() => {
    void validateNow(false);
  }, 700);
}

watch([iniFields, sandboxFields], () => {
  if (applyingConfig || loading.value) return;
  scheduleValidation();
}, { deep: true });

function resetFriendlyDrafts() {
  applyingConfig = true;
  for (const field of iniFields.value) field.value = initialIni.value[field.key] ?? field.value;
  for (const field of sandboxFields.value) field.value = initialSandbox.value[field.key] ?? field.value;
  errors.value = {};
  void nextTick(() => {
    applyingConfig = false;
  });
}

watch(activeTab, async (tab, previous) => {
  if (tabSwitching) return;
  if (tab === 'raw') {
    if (hasChanges.value) {
      const confirmed = await ui.confirm({
        title: t('config.confirmOpenRawTitle'),
        consequence: t('config.confirmOpenRawConsequence', { count: changeCount.value }, changeCount.value),
        confirmLabel: t('config.confirmDiscardOpenRaw'),
        tone: 'warning',
      });
      if (!confirmed) {
        tabSwitching = true;
        activeTab.value = previous;
        await nextTick();
        tabSwitching = false;
        return;
      }
      resetFriendlyDrafts();
    }
    selectedCategory.value = 'all';
    if (!rawDrafts[rawFile.value].loaded) await loadRaw(rawFile.value);
    return;
  }

  if (previous === 'raw' && rawAnyDirty.value) {
    const confirmed = await ui.confirm({
      title: t('config.confirmLeaveRawTitle'),
      consequence: t('config.confirmLeaveRawConsequence', { file: rawDirtyLabel.value }),
      confirmLabel: t('config.confirmDiscardRaw'),
      tone: 'warning',
    });
    if (!confirmed) {
      tabSwitching = true;
      activeTab.value = 'raw';
      await nextTick();
      tabSwitching = false;
      return;
    }
    for (const draft of [rawDrafts.ini, rawDrafts.sandbox]) {
      if (draft.content !== draft.initial) draft.content = draft.initial;
    }
  }
  selectedCategory.value = 'all';
});

watch(rawFile, (file) => {
  if (!rawDrafts[file].loaded) void loadRaw(file);
});

watch(selectedCategory, (category) => {
  if (category !== 'all' && !categories.value.some((entry) => entry.name === category)) {
    selectedCategory.value = 'all';
  }
});

watch(searchTerm, (value) => {
  if (value.trim()) selectedCategory.value = 'all';
});

async function focusFirstError() {
  const firstKey = Object.keys(errors.value)[0];
  if (!firstKey) return;
  const inSandbox = sandboxFields.value.some((field) => field.key === firstKey);
  const inIni = iniFields.value.some((field) => field.key === firstKey);
  if (inSandbox && !inIni) activeTab.value = 'sandbox';
  else if (inIni && !inSandbox) activeTab.value = 'ini';
  selectedCategory.value = 'all';
  searchTerm.value = '';
  await nextTick();
  window.setTimeout(() => {
    const element = document.querySelector<HTMLElement>(`[data-field-key="${CSS.escape(firstKey)}"]`);
    element?.scrollIntoView({ behavior: window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth', block: 'center' });
  }, 80);
}

async function saveConfig(restart: boolean) {
  if (savingMode.value || !hasChanges.value) return;
  if (restart && !serverRunning.value) {
    ui.warning(t('config.serverMustRunTitle'), t('config.serverMustRunMessage'));
    return;
  }
  window.clearTimeout(validationTimer);
  const valid = await validateNow(true);
  if (!valid) {
    await focusFirstError();
    return;
  }
  if (restart) {
    const confirmed = await ui.confirm({
      title: t('config.saveRestartTitle', { name: server.value?.name ?? t('common.server') }),
      consequence: t('config.saveRestartConsequence'),
      confirmLabel: t('config.saveAndRestartConfirm'),
      tone: 'warning',
    });
    if (!confirmed) return;
  }
  savingMode.value = restart ? 'restart' : 'save';
  try {
    const payload: {
      ini?: Record<string, ConfigValue>;
      sandbox?: Record<string, ConfigValue>;
      restart?: boolean;
    } = {};
    if (Object.keys(iniChanges.value).length) payload.ini = iniChanges.value;
    if (Object.keys(sandboxChanges.value).length) payload.sandbox = sandboxChanges.value;
    payload.restart = restart || undefined;
    const result = await api.saveConfig(serverId.value, payload);
    applyConfig({
      ini: result.ini,
      sandbox: result.sandbox,
      restartRequired: result.restartRequired,
      preset: preset.value,
    });
    ui.success(
      restart ? t('config.savedRestartTitle') : t('config.savedTitle'),
      restart ? t('config.savedRestartMessage') : t('config.savedMessage'),
    );
    if (result.warnings?.length) {
      ui.info(t('config.saveWarningsTitle'), result.warnings.join(' '));
    }
  } catch (err) {
    ui.error(t('config.saveFailed'), humanizeError(err));
  } finally {
    savingMode.value = null;
  }
}

async function discardChanges() {
  if (!hasChanges.value) return;
  const confirmed = await ui.confirm({
    title: t('config.discardTitle'),
    consequence: t('config.discardConsequence'),
    confirmLabel: t('config.discardConfirm'),
    tone: 'warning',
  });
  if (!confirmed) return;
  resetFriendlyDrafts();
  ui.info(t('config.discardedTitle'));
}

async function reloadConfig() {
  if (hasChanges.value) {
    const confirmed = await ui.confirm({
      title: t('config.reloadTitle'),
      consequence: t('config.reloadConsequence'),
      confirmLabel: t('config.reloadConfirm'),
      tone: 'warning',
    });
    if (!confirmed) return;
  }
  const ok = await loadConfig(true);
  if (ok) ui.success(t('config.reloadedTitle'));
}

async function applyRestartRequired() {
  if (!server.value) return;
  const running = serverRunning.value;
  const confirmed = await ui.confirm({
    title: running
      ? t('config.restartConfirmTitle', { name: server.value.name })
      : t('config.startConfirmTitle', { name: server.value.name }),
    consequence: running ? t('config.restartConfirmConsequence') : t('config.startConfirmConsequence'),
    confirmLabel: running ? t('config.restartNow') : t('config.startServer'),
    tone: 'warning',
  });
  if (!confirmed) return;
  restartingNow.value = true;
  try {
    const result = await servers.act(running ? 'restart' : 'start');
    ui.success(running ? t('config.restartRequested') : t('config.startRequested'), result.message);
    if (running) {
      window.clearTimeout(restartReloadTimer);
      restartReloadTimer = window.setTimeout(() => {
        restartReloadTimer = undefined;
        if (!hasChanges.value && !rawAnyDirty.value) void loadConfig(true);
      }, 5000);
    }
  } catch (err) {
    ui.error(t('config.applyFailed'), humanizeError(err));
  } finally {
    restartingNow.value = false;
  }
}

async function loadRaw(file: 'ini' | 'sandbox', force = false) {
  const draft = rawDrafts[file];
  if (draft.loading) return;
  if (draft.loaded && !force) return;
  if (force && draft.content !== draft.initial) {
    const confirmed = await ui.confirm({
      title: t('config.reloadRawTitle'),
      consequence: t('config.reloadRawConsequence'),
      confirmLabel: t('config.reloadFileConfirm'),
      tone: 'warning',
    });
    if (!confirmed) return;
  }
  draft.loading = true;
  draft.error = '';
  try {
    const result = await api.rawConfig(serverId.value, file);
    draft.content = result.content;
    draft.initial = result.content;
    draft.loaded = true;
  } catch (err) {
    draft.error = humanizeError(err, t('config.rawLoadFailed'));
  } finally {
    draft.loading = false;
  }
}

async function saveRaw(restart: boolean) {
  if (!rawDirty.value || savingRaw.value) return;
  if (restart && !serverRunning.value) {
    ui.warning(t('config.serverMustRunTitle'), t('config.serverMustRunMessage'));
    return;
  }
  if (restart) {
    const confirmed = await ui.confirm({
      title: t('config.rawRestartTitle', { file: rawFile.value }),
      consequence: t('config.rawRestartConsequence'),
      confirmLabel: t('config.saveAndRestartConfirm'),
      tone: 'warning',
    });
    if (!confirmed) return;
  }
  savingRaw.value = true;
  rawDraft.value.error = '';
  try {
    const result = await api.saveRawConfig(serverId.value, rawFile.value, rawDraft.value.content);
    rawDraft.value.initial = rawDraft.value.content;
    rawDraft.value.loaded = true;
    rawDraft.value.error = '';
    restartRequired.value = result.restartRequired;
    if (!hasChanges.value) await loadConfig(true);
    ui.success(
      restart ? t('config.rawSavedRestartTitle') : t('config.rawSavedTitle'),
      restart ? t('config.rawSavedRestartMessage') : t('config.rawSavedMessage'),
    );
    if (restart) {
      try {
        const response = await servers.act('restart');
        ui.success(t('config.restartRequested'), response.message);
      } catch (err) {
        ui.error(t('config.restartFailed'), humanizeError(err));
      }
    }
  } catch (err) {
    rawDraft.value.error = humanizeError(err, t('config.rawSaveFailedMessage'));
    ui.error(t('config.rawSaveFailed'), rawDraft.value.error);
  } finally {
    savingRaw.value = false;
  }
}

watch(
  () => events.serverRevision,
  () => {
    if (activeTab.value !== 'raw' && !hasChanges.value && applied.value) {
      window.setTimeout(() => void loadConfig(true), 250);
    }
  },
);

watch(
  () => (activeTab.value === 'raw' ? rawAnyDirty.value : hasChanges.value),
  (visible) => ui.setBottomActionBar(visible),
  { immediate: true },
);

function applyRouteTab() {
  const tab = route.query.tab;
  if (tab === 'raw' || tab === 'ini' || tab === 'sandbox') {
    activeTab.value = String(tab);
  }
}

watch(() => route.query.tab, applyRouteTab);

onMounted(() => {
  applyRouteTab();
  void loadConfig();
});

const browserDirty = computed(() => hasChanges.value || rawAnyDirty.value);

function onBeforeUnload(event: BeforeUnloadEvent) {
  event.preventDefault();
  event.returnValue = '';
}

watch(
  browserDirty,
  (dirty) => {
    if (dirty) window.addEventListener('beforeunload', onBeforeUnload);
    else window.removeEventListener('beforeunload', onBeforeUnload);
  },
  { immediate: true },
);

onBeforeRouteLeave(async (to) => {
  if (!browserDirty.value || to.name === 'login') return true;
  const message = hasChanges.value
    ? t('config.leaveCurated', { count: changeCount.value }, changeCount.value)
    : t('config.leaveRaw', { file: rawDirtyLabel.value });
  return await ui.confirm({
    title: t('config.leaveTitle'),
    consequence: t('config.leaveConsequence', { message }),
    confirmLabel: t('config.discardLeave'),
    tone: 'warning',
  });
});

onBeforeUnmount(() => {
  window.clearTimeout(validationTimer);
  window.clearTimeout(restartReloadTimer);
  window.removeEventListener('beforeunload', onBeforeUnload);
  ui.setBottomActionBar(false);
});
</script>

<template>
  <div :class="hasChanges || rawAnyDirty ? 'pb-24' : ''">
    <PageHeader :title="t('config.title')">
      <template #actions>
        <Button variant="ghost" size="sm" :loading="reloading" @click="reloadConfig">
          <template #icon><RefreshCw :size="13" /></template>
          {{ t('config.reload') }}
        </Button>
        <Button variant="secondary" size="sm" @click="activeTab = 'raw'">
          <template #icon><Code2 :size="13" /></template>
          {{ t('config.rawEditor') }}
        </Button>
      </template>
    </PageHeader>

    <!-- Restart required -->
    <div
      v-if="restartRequired"
      class="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-md border border-amber/30 bg-amber/[0.07] px-4 py-3"
      role="status"
    >
      <div class="flex items-start gap-2.5">
        <RotateCw :size="15" class="mt-0.5 shrink-0 text-amber" />
        <div>
          <p class="text-[12px] font-semibold text-ink">{{ t('config.restartTitle') }}</p>
          <p class="mt-0.5 text-[11px] text-muted">
            {{ t('config.restartDescription') }}
          </p>
        </div>
      </div>
      <Button variant="primary" size="sm" :loading="restartingNow" @click="applyRestartRequired">
        <template #icon><RotateCw :size="12" /></template>
        {{ serverRunning ? t('config.restartNow') : t('config.startServer') }}
      </Button>
    </div>

    <div
      v-if="error"
      class="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-md border border-red/30 bg-red/[0.06] px-4 py-3"
      role="alert"
    >
      <p class="flex items-center gap-2 text-[12px] text-red-hi">
        <AlertTriangle :size="13" />
        {{ error }}
      </p>
      <Button variant="ghost" size="sm" @click="loadConfig()">{{ t('common.tryAgain') }}</Button>
    </div>

    <Tabs v-model="activeTab" :tabs="configTabs" :aria-label="t('config.tabsLabel')" />

    <!-- Friendly editor -->
    <div v-if="activeTab !== 'raw'" class="mt-4">
      <div class="mb-3 flex flex-col gap-2.5 xl:flex-row xl:items-center xl:justify-between">
        <div class="flex min-w-0 items-center gap-2 font-mono text-[11px] tracking-[0.06em] text-faint">
          <FileCode2 :size="11" class="text-orange" />
          <span class="truncate normal-case tracking-normal">{{ currentFile.path }}</span>
          <CopyButton :value="currentFile.path" :label="t('config.configPath')" />
          <span class="hidden h-3 w-px bg-line sm:block" />
          <span class="hidden sm:inline">{{ t('config.fieldsCount', { visible: visibleFields.length, total: currentFields.length }) }}</span>
          <span v-if="preset" class="hidden rounded border border-violet/20 bg-violet/[0.06] px-1 py-0.5 text-[11px] text-violet sm:inline">
            {{ preset }}
          </span>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <div class="relative min-w-0 flex-1 sm:w-64 sm:flex-none">
            <Search :size="12" class="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-faint" />
            <input
              v-model="searchTerm"
              type="text"
              data-search-input
              :placeholder="t('config.searchPlaceholder')"
              :aria-label="t('config.searchLabel')"
              class="h-8 w-full rounded border border-line bg-panel pl-8 pr-7 text-[12px] text-ink outline-none placeholder:text-faint focus:border-linehi focus:ring-1 focus:ring-orange/30"
            />
            <button
              v-if="searchTerm"
              type="button"
              class="absolute right-1.5 top-1/2 flex h-5 w-5 -translate-y-1/2 items-center justify-center rounded text-faint hover:text-ink"
              :aria-label="t('config.clearSearch')"
              @click="searchTerm = ''"
            >
              <X :size="11" />
            </button>
          </div>
          <div class="flex items-center gap-2 rounded border border-line bg-panel px-2.5 py-1">
            <Toggle v-model="showAdvanced" :label="t('config.advanced')" :aria-label="t('config.showAdvanced')" />
            <span v-if="!showAdvanced && hiddenAdvancedCount" class="font-mono text-[11px] text-faint">
              +{{ hiddenAdvancedCount }}
            </span>
          </div>
        </div>
      </div>

      <!-- Mobile categories -->
      <div class="mb-3 flex items-center gap-1 overflow-x-auto pb-0.5 scroll-thin lg:hidden">
        <button
          type="button"
          class="flex min-h-10 shrink-0 items-center rounded border px-2.5 py-1 font-mono text-[11px] tracking-[0.06em] sm:min-h-0 sm:px-2"
          :class="selectedCategory === 'all' ? 'border-orange/35 bg-orange/[0.08] text-orange' : 'border-line bg-panel text-faint'"
          @click="selectedCategory = 'all'"
        >
          {{ t('config.allWithCount', { visible: visibleBaseFields.length, total: currentFields.length }) }}
        </button>
        <button
          v-for="category in categories"
          :key="category.name"
          type="button"
          class="flex min-h-10 shrink-0 items-center gap-1 rounded border px-2.5 py-1 font-mono text-[11px] tracking-[0.06em] sm:min-h-0 sm:px-2"
          :class="selectedCategory === category.name ? 'border-orange/35 bg-orange/[0.08] text-orange' : 'border-line bg-panel text-faint'"
          @click="selectedCategory = category.name"
        >
          <component :is="category.icon" :size="10" />
          {{ category.label }}
          <span>{{ category.count }}</span>
        </button>
      </div>

      <div class="grid gap-4 lg:grid-cols-[190px_minmax(0,1fr)]">
        <!-- Category sidebar -->
        <aside class="hidden lg:block">
          <div class="sticky top-[72px] space-y-3">
            <div class="overflow-hidden rounded-lg border border-line bg-panel shadow-card">
              <div class="flex items-center justify-between border-b border-line px-3 py-2.5">
                <p class="font-mono text-[11px] tracking-[0.08em] text-faint">{{ t('config.visibleCategories') }}</p>
                <span class="font-mono text-[11px] text-faint">{{ t('config.keysCount', { count: currentFields.length }) }}</span>
              </div>
              <div class="p-1.5">
                <button
                  type="button"
                  class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[11px] transition-colors"
                  :class="selectedCategory === 'all' ? 'bg-orange/[0.08] text-orange' : 'text-muted hover:bg-panel2 hover:text-ink'"
                  @click="selectedCategory = 'all'"
                >
                  <Layers :size="12" class="shrink-0" />
                  <span class="flex-1">{{ t('config.allVisible') }}</span>
                  <span class="font-mono text-[11px] text-faint">{{ visibleBaseFields.length }} / {{ currentFields.length }}</span>
                </button>
                <button
                  v-for="category in categories"
                  :key="category.name"
                  type="button"
                  class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[11px] transition-colors"
                  :class="selectedCategory === category.name ? 'bg-orange/[0.08] text-orange' : 'text-muted hover:bg-panel2 hover:text-ink'"
                  @click="selectedCategory = category.name"
                >
                  <component :is="category.icon" :size="12" class="shrink-0" />
                  <span class="flex-1 truncate">{{ category.label }}</span>
                  <span class="font-mono text-[11px] text-faint">{{ category.count }}</span>
                </button>
              </div>
            </div>

            <div class="rounded-lg border border-line bg-panel/70 p-3">
              <p class="font-mono text-[11px] tracking-[0.08em] text-faint">{{ t('config.fileOnDisk') }}</p>
              <p class="mt-1.5 break-all font-mono text-[11px] leading-relaxed text-muted">{{ currentFile.path }}</p>
              <div class="mt-2.5 flex items-center justify-between border-t border-line/60 pt-2">
                <span class="font-mono text-[11px] tracking-[0.06em] text-faint">{{ t('config.keyCoverage') }}</span>
                <span class="font-mono text-[11px]" :class="errorCount ? 'text-red-hi' : 'text-lime'">
                  {{ errorCount ? t('common.errors', { count: errorCount }, errorCount) : t('config.allEditable') }}
                </span>
              </div>
            </div>

            <div v-if="!showAdvanced && hiddenAdvancedCount" class="rounded border border-line bg-panel/50 p-3">
              <p class="text-[11px] leading-relaxed text-faint">
                {{ t('config.hiddenAdvanced', { count: hiddenAdvancedCount }, hiddenAdvancedCount) }}
              </p>
            </div>
          </div>
        </aside>

        <!-- Fields -->
        <div class="min-w-0">
          <div v-if="loading" class="space-y-4">
            <Skeleton v-for="n in 3" :key="n" class="h-64" />
          </div>

          <div v-else-if="!visibleFields.length" class="rounded-lg border border-dashed border-line bg-panel/40">
            <EmptyState
              :title="t('config.noFieldsTitle')"
              :description="
                term
                  ? t('config.noFieldsSearchDescription')
                  : t('config.noFieldsCategoryDescription')
              "
              :icon="Search"
            >
              <Button variant="ghost" size="sm" @click="searchTerm = ''; selectedCategory = 'all'">
                {{ t('config.resetFilters') }}
              </Button>
            </EmptyState>
          </div>

          <div v-else class="space-y-4">
            <div class="flex items-center justify-between px-0.5">
              <p class="font-mono text-[11px] tracking-[0.08em] text-faint">
                {{ selectedCategoryLabel }}
                <span class="text-linehi">/</span>
                {{ t('config.fieldsShown', { visible: visibleFields.length, total: currentFields.length }) }}
                <span v-if="term" class="ml-1 text-orange">{{ t('config.searchActive') }}</span>
              </p>
              <span class="hidden items-center gap-1 font-mono text-[11px] text-faint sm:flex">
                <span class="h-1.5 w-1.5 rounded-full bg-orange" />
                {{ t('config.changesOrange') }}
              </span>
            </div>

            <Panel
              v-for="group in groupedFields"
              :key="group.name"
              flush
              :title="group.label"
              :description="group.description"
              :icon="group.icon"
            >
              <template #actions>
                <span class="font-mono text-[11px] tracking-[0.06em] text-faint">
                  {{ t('config.fieldCount', { count: group.fields.length }, group.fields.length) }}
                </span>
              </template>
              <div class="divide-y divide-line/50">
                <ConfigFieldRow
                  v-for="field in group.fields"
                  :key="field.key"
                  :field="field"
                  :error="errors[field.key]"
                  :dirty="activeDirtyKeys.has(field.key)"
                  :disabled="savingMode !== null"
                  @update="(value) => setFieldValue(field, value)"
                />
              </div>
            </Panel>

            <p class="px-1 font-mono text-[11px] leading-relaxed tracking-[0.06em] text-faint">
              {{ t('config.everyKeyNote') }}
            </p>
          </div>
        </div>
      </div>
    </div>

    <!-- Raw editor -->
    <div v-else class="mt-4">
      <div class="overflow-hidden rounded-lg border border-line bg-panel shadow-card">
        <div class="flex flex-wrap items-center justify-between gap-2 border-b border-line bg-elev/60 px-3 py-2">
          <div class="flex items-center gap-1">
            <button
              v-for="file in ['ini', 'sandbox'] as const"
              :key="file"
              type="button"
              class="flex items-center gap-1.5 rounded border px-2 py-1 font-mono text-[11px] tracking-[0.06em] transition-colors"
              :class="rawFile === file ? 'border-orange/35 bg-orange/[0.08] text-orange' : 'border-line bg-panel text-faint hover:text-muted'"
              @click="rawFile = file"
            >
              <span v-if="rawDrafts[file].content !== rawDrafts[file].initial" class="h-1 w-1 rounded-full bg-orange" />
              {{ file === 'ini' ? iniFileName : sandboxFileName }}
            </button>
          </div>
          <div class="flex items-center gap-2">
            <span class="font-mono text-[11px] tracking-[0.06em]" :class="rawDirty ? 'text-amber' : 'text-faint'">
              {{ rawDirty ? t('config.unsaved') : t('config.saved') }}
            </span>
            <span class="font-mono text-[11px] text-faint">{{ t('config.linesCount', { count: rawDraft.content.split('\n').length }) }}</span>
            <IconButton :label="t('config.reloadRawFile')" size="sm" variant="outline" :disabled="rawDraft.loading" @click="loadRaw(rawFile, true)">
              <RefreshCw />
            </IconButton>
            <Button variant="secondary" size="sm" :loading="savingRaw" :disabled="!rawDirty" @click="saveRaw(false)">
              <template #icon><Save :size="12" /></template>
              {{ t('config.saveRaw') }}
            </Button>
            <Button
              variant="primary"
              size="sm"
              :loading="savingRaw"
              :disabled="!rawDirty || !serverRunning"
              :title="!serverRunning ? t('config.serverMustRunMessage') : undefined"
              @click="saveRaw(true)"
            >
              <template #icon><RotateCw :size="12" /></template>
              {{ t('config.saveAndRestart') }}
            </Button>
          </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-2 border-b border-line px-3 py-1.5 font-mono text-[11px] tracking-[0.06em] text-faint">
          <span class="flex min-w-0 items-center gap-1.5">
            <FileCode2 :size="10" />
            <span class="truncate normal-case tracking-normal">{{ rawFile === 'ini' ? iniPath : sandboxPath }}</span>
            <CopyButton :value="rawFile === 'ini' ? iniPath : sandboxPath" :label="t('config.rawFilePath')" />
          </span>
          <span>{{ t('config.verbatimWrite') }}</span>
        </div>

        <div v-if="rawDraft.error" class="flex items-center gap-2 border-b border-red/20 bg-red/[0.05] px-3 py-2 text-[11px] text-red-hi">
          <AlertTriangle :size="12" />
          {{ rawDraft.error }}
        </div>

        <div class="h-[clamp(360px,calc(100dvh-25rem),720px)] p-2">
          <div v-if="rawDraft.loading" class="space-y-1 p-3">
            <Skeleton v-for="n in 14" :key="n" class="h-4" :class="n % 4 === 0 ? 'w-2/3' : n % 3 === 0 ? 'w-5/6' : 'w-full'" />
          </div>
          <CodeEditor
            v-else
            v-model="rawContent"
            :aria-label="rawFile === 'ini' ? t('config.rawEditorAriaIni') : t('config.rawEditorAriaSandbox')"
          />
        </div>
      </div>

      <div class="mt-3 flex flex-wrap items-start gap-2 rounded-md border border-amber/15 bg-amber/[0.035] px-3 py-2.5">
        <AlertTriangle :size="12" class="mt-0.5 shrink-0 text-amber/70" />
        <p class="max-w-3xl text-[11px] leading-relaxed text-muted">
          {{ t('config.rawWarning') }}
        </p>
      </div>
    </div>

    <!-- Sticky action bar -->
    <Transition
      enter-active-class="transition duration-150 ease-out"
      enter-from-class="translate-y-2 opacity-0"
      leave-active-class="transition duration-100 ease-in"
      leave-to-class="translate-y-2 opacity-0"
    >
      <div
        v-if="(activeTab === 'raw' ? rawDirty : hasChanges)"
        class="fixed inset-x-3 bottom-3 z-40 lg:left-[240px] lg:right-6"
      >
        <div class="mx-auto flex max-w-[1392px] flex-wrap items-center gap-2 rounded-lg border border-orange/30 bg-panel/95 p-2.5 shadow-lift backdrop-blur">
          <span class="ml-1 flex h-5 w-5 items-center justify-center rounded-full bg-orange/15">
            <span class="h-1.5 w-1.5 animate-pulse rounded-full bg-orange" />
          </span>
          <div class="min-w-0 flex-1">
            <p class="text-[12px] font-medium text-ink">
              <template v-if="activeTab === 'raw'">
                {{ t('config.unsavedRawEdits', { file: rawFileName }) }}
              </template>
              <template v-else>
                {{ t('config.unsavedChangesCount', { count: changeCount }, changeCount) }}
              </template>
            </p>
            <p class="mt-0.5 font-mono text-[11px] tracking-[0.06em]" :class="errorCount ? 'text-red-hi' : 'text-faint'">
              <template v-if="activeTab === 'raw'">{{ t('config.rawSaveNote') }}</template>
              <template v-else-if="errorCount">{{ t('config.validationErrors', { count: errorCount }, errorCount) }}</template>
              <template v-else>{{ t('config.restartRequiredNote') }}</template>
            </p>
          </div>
          <div class="flex flex-wrap items-center gap-2">
            <template v-if="activeTab === 'raw'">
              <Button variant="ghost" size="sm" :disabled="savingRaw" @click="loadRaw(rawFile, true)">{{ t('common.discard') }}</Button>
              <Button variant="secondary" size="sm" :loading="savingRaw" @click="saveRaw(false)">{{ t('config.saveRaw') }}</Button>
              <Button
                variant="primary"
                size="sm"
                :loading="savingRaw"
                :disabled="!serverRunning"
                @click="saveRaw(true)"
              >
                <template #icon><RotateCw :size="12" /></template>
                {{ t('config.saveAndRestart') }}
              </Button>
            </template>
            <template v-else>
              <Button variant="ghost" size="sm" :disabled="savingMode !== null" @click="discardChanges">{{ t('common.discard') }}</Button>
              <Button variant="secondary" size="sm" :loading="savingMode === 'save'" :disabled="savingMode !== null" @click="saveConfig(false)">
                <template #icon><Save :size="12" /></template>
                {{ t('common.save') }}
              </Button>
              <Button
                variant="primary"
                size="sm"
                :loading="savingMode === 'restart'"
                :disabled="savingMode !== null || !serverRunning"
                :title="!serverRunning ? t('config.serverMustRunMessage') : undefined"
                @click="saveConfig(true)"
              >
                <template #icon><RotateCw :size="12" /></template>
                {{ t('config.saveAndRestart') }}
              </Button>
            </template>
          </div>
        </div>
      </div>
    </Transition>
  </div>
</template>