import { defineStore } from 'pinia';
import { ref } from 'vue';

export type ToastTone = 'success' | 'error' | 'info' | 'warning';

export interface Toast {
  id: number;
  tone: ToastTone;
  title: string;
  message?: string;
  duration: number;
}

export interface ConfirmRequest {
  title: string;
  consequence: string;
  confirmLabel?: string;
  tone?: 'danger' | 'warning';
  requireText?: string;
  requireLabel?: string;
}

interface ConfirmState extends ConfirmRequest {
  open: boolean;
  loading: boolean;
}

let nextToastId = 1;

export const useUiStore = defineStore('ui', () => {
  const toasts = ref<Toast[]>([]);
  const paletteOpen = ref(false);
  const mobileNavOpen = ref(false);
  const bottomActionBar = ref(false);
  const confirmState = ref<ConfirmState | null>(null);
  let confirmResolver: ((value: boolean) => void) | null = null;

  function push(tone: ToastTone, title: string, message?: string, duration?: number) {
    const toast: Toast = {
      id: nextToastId++,
      tone,
      title,
      message,
      duration: duration ?? (tone === 'error' ? 8000 : 4500),
    };
    toasts.value.push(toast);
    if (toasts.value.length > 4) toasts.value.splice(0, toasts.value.length - 4);
    return toast.id;
  }

  function success(title: string, message?: string) {
    return push('success', title, message);
  }
  function error(title: string, message?: string) {
    return push('error', title, message);
  }
  function info(title: string, message?: string) {
    return push('info', title, message);
  }
  function warning(title: string, message?: string) {
    return push('warning', title, message);
  }

  function dismiss(id: number) {
    toasts.value = toasts.value.filter((toast) => toast.id !== id);
  }

  function togglePalette(force?: boolean) {
    paletteOpen.value = force ?? !paletteOpen.value;
  }

  function openMobileNav() {
    mobileNavOpen.value = true;
  }

  function closeMobileNav() {
    mobileNavOpen.value = false;
  }

  function setBottomActionBar(visible: boolean) {
    bottomActionBar.value = visible;
  }

  function confirm(request: ConfirmRequest): Promise<boolean> {
    if (confirmResolver) {
      confirmResolver(false);
      confirmResolver = null;
    }
    confirmState.value = { ...request, open: true, loading: false };
    return new Promise<boolean>((resolve) => {
      confirmResolver = resolve;
    });
  }

  function setConfirmLoading(loading: boolean) {
    if (confirmState.value) confirmState.value.loading = loading;
  }

  function resolveConfirm(value: boolean) {
    if (!confirmState.value) return;
    confirmState.value.open = false;
    const resolver = confirmResolver;
    confirmResolver = null;
    resolver?.(value);
    window.setTimeout(() => {
      if (!confirmState.value?.open) confirmState.value = null;
    }, 180);
  }

  return {
    toasts,
    paletteOpen,
    mobileNavOpen,
    bottomActionBar,
    confirmState,
    push,
    success,
    error,
    info,
    warning,
    dismiss,
    togglePalette,
    openMobileNav,
    closeMobileNav,
    setBottomActionBar,
    confirm,
    setConfirmLoading,
    resolveConfirm,
  };
});