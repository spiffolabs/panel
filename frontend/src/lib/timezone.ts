import { ref } from 'vue';

/**
 * The panel display timezone comes from /settings. It only affects formatting;
 * server schedules remain UTC per the API contract.
 */
const displayTimezone = ref<string | undefined>(undefined);

export function setDisplayTimezone(value: string | undefined): void {
  displayTimezone.value = value || undefined;
}

export function getDisplayTimezone(): string | undefined {
  return displayTimezone.value;
}

export function isValidTimezone(value: string | undefined): boolean {
  if (!value) return false;
  try {
    new Intl.DateTimeFormat('en-US', { timeZone: value }).format(new Date());
    return true;
  } catch {
    return false;
  }
}