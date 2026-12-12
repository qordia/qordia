/** A button of class `className` that shows `text` and calls `onClick` when pressed. */
export function button(text: string, className: string, onClick: () => void): HTMLButtonElement {
  const made = document.createElement('button');
  made.type = 'button';
  made.className = className;
  made.textContent = text;
  made.addEventListener('click', onClick);
  return made;
}

/** A × button, named `label` for screen readers, such as `Close`, that calls `onClose`. */
export function closeButton(label: string, onClose: () => void): HTMLButtonElement {
  const made = button('×', 'q-close', onClose);
  made.setAttribute('aria-label', label);
  return made;
}
