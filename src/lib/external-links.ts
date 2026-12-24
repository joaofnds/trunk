import { openUrl } from "@tauri-apps/plugin-opener";
import { reportErrorToast } from "./error-report.js";

// Svelte action for rendered-markdown containers ({@html} output). A single
// delegated click listener intercepts clicks landing on an <a>, cancels the
// in-app navigation, and hands external URLs to the OS browser via the opener.
// This is the render-layer link handling of the four-layer security stack
// (grill §3.4); the Rust `on_navigation` guard is the authoritative backstop.
export function externalLinks(node: HTMLElement) {
	function handler(event: MouseEvent) {
		if (!(event.target instanceof Element)) return;

		const href = event.target.closest("a")?.getAttribute("href");
		if (!href) return;
		// In-page anchors keep their default scroll behavior.
		if (href.startsWith("#")) return;
		event.preventDefault();
		if (/^(https?|mailto|tel):/i.test(href)) {
			openUrl(href).catch((error: unknown) =>
				reportErrorToast(error, "Could not open the link"),
			);
		}
	}
	// auxclick covers middle-click, which fires no `click` event but would still
	// trigger a webview navigation to the href.
	node.addEventListener("click", handler);
	node.addEventListener("auxclick", handler);
	return {
		destroy() {
			node.removeEventListener("click", handler);
			node.removeEventListener("auxclick", handler);
		},
	};
}
