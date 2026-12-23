let locks = 0;
let previousOverflow = '';

/** Reference-counted body scroll lock shared by modals, drawers, palette and mobile nav. */
export function lockScroll(): void {
  if (typeof document === 'undefined') return;
  if (locks === 0) {
    previousOverflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
  }
  locks += 1;
}

export function unlockScroll(): void {
  if (typeof document === 'undefined' || locks === 0) return;
  locks -= 1;
  if (locks === 0) {
    document.body.style.overflow = previousOverflow;
    previousOverflow = '';
  }
}
