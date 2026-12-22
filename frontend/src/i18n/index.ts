import { createI18n } from 'vue-i18n';
import en, { type MessageSchema } from './en';
import ru from './ru';

declare module 'vue-i18n' {
  // eslint-disable-next-line @typescript-eslint/no-empty-object-type
  export interface DefineLocaleMessage extends MessageSchema {}
}

export type AppLocale = 'ru' | 'en';

const STORAGE_KEY = 'spiffo.locale';

function isAppLocale(value: string | null): value is AppLocale {
  return value === 'ru' || value === 'en';
}

function readStoredLocale(): AppLocale {
  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (isAppLocale(stored)) return stored;
  } catch {
    /* storage may be unavailable in private modes */
  }
  return 'ru';
}

export const i18n = createI18n({
  legacy: false,
  locale: readStoredLocale(),
  fallbackLocale: 'en',
  messages: { ru, en },
  missingWarn: import.meta.env.DEV,
  fallbackWarn: false,
});

export function getLocale(): AppLocale {
  return i18n.global.locale.value as AppLocale;
}

export function applyLocaleDocumentAttributes(locale: AppLocale): void {
  if (typeof document !== 'undefined') {
    document.documentElement.lang = locale;
    const description = document.querySelector<HTMLMetaElement>('meta[name="description"]');
    if (description) description.content = i18n.global.t('app.metaDescription');
  }
}

export function setLocale(locale: AppLocale): void {
  i18n.global.locale.value = locale;
  try {
    localStorage.setItem(STORAGE_KEY, locale);
  } catch {
    /* ignore storage errors */
  }
  applyLocaleDocumentAttributes(locale);
}

applyLocaleDocumentAttributes(getLocale());

export { en, ru };
export type { MessageSchema };
export default i18n;
