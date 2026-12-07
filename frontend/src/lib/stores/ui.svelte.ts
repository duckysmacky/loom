import { MediaQuery } from 'svelte/reactivity';

/** App-wide overlay state: command palette, quick-capture and new-node modals, onboarding tour. */
export const overlays = $state({
	paletteOpen: false,
	captureOpen: false,
	newOpen: false,
	tourOpen: false
});

/** Phone layout: matches the `max-width: 700px` breakpoint used in component styles. */
export const phone = new MediaQuery('(max-width: 700px)');

/** Phone-only collapsible board filters; module level so switching board views keeps it. */
export const boardPanels = $state({ filtersOpen: false });
