import "@testing-library/jest-dom/vitest";
import { configure } from "@testing-library/svelte";
import { beforeEach, expect } from "vitest";
import { dismissToasts } from "./src/__tests__/helpers/dismiss-toasts.js";
import { fillInPlatform } from "./src/__tests__/helpers/fill-in-platform.js";
import { isEnabled } from "./src/drive-gestures.js";

// A `findBy` or `waitFor` gives up after this long. The library's 1 s let a
// machine busy with other work fail a RepoView mount that takes 250 ms at rest.
// It stays under Vitest's own test timeout, so a query that fails still reports
// what it looked for.
configure({ asyncUtilTimeout: 4000 });

fillInPlatform();

// The library's own two read the native attribute alone, so they would call
// every `Button` enabled, which says it is disabled with `aria-disabled`. A busy
// one says it too, and is not greyed.
function isDisabled(element: HTMLElement): boolean {
	return !isEnabled(element) && !element.matches('[aria-busy="true"]:enabled');
}

expect.extend({
	toBeDisabled: (element: HTMLElement) => ({
		pass: isDisabled(element),
		message: () => `Whether it is disabled: ${element.outerHTML}`,
	}),
	toBeEnabled: (element: HTMLElement) => ({
		pass: !isDisabled(element),
		message: () => `Whether it is enabled: ${element.outerHTML}`,
	}),
});

// The window keeps one list of toasts, which outlives the test that showed them.
beforeEach(dismissToasts);
