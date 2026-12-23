<script setup lang="ts" generic="T">
import { useI18n } from 'vue-i18n';
import { Inbox } from 'lucide-vue-next';
import Skeleton from './Skeleton.vue';
import type { TableColumn } from './types';

withDefaults(
  defineProps<{
    columns: TableColumn[];
    rows: T[];
    rowKey: (row: T) => string;
    loading?: boolean;
    skeletonRows?: number;
    minWidth?: string;
    stickyFirst?: boolean;
    clickable?: boolean;
    ariaLabel?: string;
    emptyTitle?: string;
    emptyDescription?: string;
  }>(),
  {
    loading: false,
    skeletonRows: 6,
    minWidth: '640px',
    stickyFirst: true,
    clickable: false,
  },
);

const { t } = useI18n();

const emit = defineEmits<{ rowClick: [row: T] }>();

function alignClass(align: TableColumn['align']) {
  if (align === 'right') return 'text-right';
  if (align === 'center') return 'text-center';
  return 'text-left';
}

function hideClass(hide?: TableColumn['hideBelow']) {
  if (hide === 'md') return 'hidden md:table-cell';
  if (hide === 'lg') return 'hidden lg:table-cell';
  if (hide === 'xl') return 'hidden xl:table-cell';
  if (hide === 'sm') return 'hidden sm:table-cell';
  return '';
}
</script>

<template>
  <div class="relative">
    <div v-if="loading || rows.length" class="overflow-x-auto scroll-thin">
      <table class="w-full border-collapse text-[14px]" :style="{ minWidth }" :aria-label="ariaLabel ?? t('ui.table.defaultLabel')">
        <thead>
          <tr class="border-b border-line bg-inset/70">
            <th
              v-for="(column, index) in columns"
              :key="column.key"
              scope="col"
              class="table-head whitespace-nowrap px-3 py-3 font-semibold"
              :class="[
                alignClass(column.align),
                hideClass(column.hideBelow),
                index === 0 ? 'pl-4 sm:pl-5' : '',
                index === columns.length - 1 ? 'pr-4 sm:pr-5' : '',
                stickyFirst && index === 0 ? 'sticky left-0 z-10 border-r border-line/50 bg-inset' : '',
              ]"
              :style="column.width ? { width: column.width } : undefined"
            >
              {{ column.label }}
            </th>
          </tr>
        </thead>
        <tbody v-if="loading">
          <tr v-for="n in skeletonRows" :key="`skeleton-${n}`" class="border-b border-line/50">
            <td
              v-for="(column, index) in columns"
              :key="column.key"
              class="px-3 py-3"
              :class="[hideClass(column.hideBelow), stickyFirst && index === 0 ? 'sticky left-0 bg-panel' : '']"
            >
              <Skeleton class="h-3.5" :class="column.key === columns[0].key ? 'w-28' : 'w-20'" />
            </td>
          </tr>
        </tbody>
        <tbody v-else-if="rows.length">
          <tr
            v-for="row in rows"
            :key="rowKey(row)"
            class="group border-b border-line/50 transition-colors duration-150 last:border-0 hover:bg-panel2/70"
            :class="clickable ? 'cursor-pointer' : ''"
            @click="clickable && emit('rowClick', row)"
          >
            <td
              v-for="(column, index) in columns"
              :key="column.key"
              class="px-3 py-3.5 align-middle"
              :class="[
                alignClass(column.align),
                hideClass(column.hideBelow),
                index === 0 ? 'pl-4 sm:pl-5' : '',
                index === columns.length - 1 ? 'pr-4 sm:pr-5' : '',
                stickyFirst && index === 0
                  ? 'sticky left-0 z-[1] border-r border-line/40 bg-panel transition-colors group-hover:bg-panel2'
                  : '',
              ]"
            >
              <slot
                :name="`cell-${column.key}`"
                :row="row"
                :value="(row as Record<string, unknown>)[column.key]"
                :column="column"
              >
                {{ (row as Record<string, unknown>)[column.key] ?? '—' }}
              </slot>
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <div v-if="!loading && !rows.length" class="bg-elev/10 px-6 py-10 text-center">
      <slot name="empty">
        <Inbox :size="22" class="mx-auto mb-3 text-faint" :stroke-width="1.4" />
        <p class="text-[15px] font-semibold text-ink">{{ emptyTitle ?? t('ui.table.emptyTitle') }}</p>
        <p class="mx-auto mt-1.5 max-w-md text-[14px] leading-relaxed text-muted">{{ emptyDescription ?? t('ui.table.emptyDescription') }}</p>
        <div v-if="$slots.emptyAction" class="mt-4">
          <slot name="emptyAction" />
        </div>
      </slot>
    </div>

    <div v-if="$slots.footer" class="border-t border-line/60 px-4 py-3 sm:px-5">
      <slot name="footer" />
    </div>
  </div>
</template>