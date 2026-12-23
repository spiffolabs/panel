<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import { setLocale, type AppLocale } from '@/i18n';

const { t, locale } = useI18n();

const options: Array<{ code: AppLocale; labelKey: 'locale.ru' | 'locale.en'; ariaKey: 'locale.switchToRussian' | 'locale.switchToEnglish' }> = [
  { code: 'ru', labelKey: 'locale.ru', ariaKey: 'locale.switchToRussian' },
  { code: 'en', labelKey: 'locale.en', ariaKey: 'locale.switchToEnglish' },
];

function choose(code: AppLocale) {
  if (locale.value !== code) setLocale(code);
}
</script>

<template>
  <div
    role="group"
    :aria-label="t('locale.label')"
    class="inline-flex shrink-0 items-center rounded-md border border-line bg-panel p-0.5 font-mono text-[12px] font-medium tracking-[0.04em]"
  >
    <button
      v-for="option in options"
      :key="option.code"
      type="button"
      class="min-h-8 min-w-8 rounded px-2.5 py-1 transition-colors duration-150 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-orange"
      :class="
        locale === option.code
          ? 'bg-blood/20 text-blood-hi'
          : 'text-faint hover:text-ink'
      "
      :aria-pressed="locale === option.code"
      :aria-label="t(option.ariaKey)"
      :title="t(option.ariaKey)"
      @click="choose(option.code)"
    >
      {{ t(option.labelKey) }}
    </button>
  </div>
</template>
