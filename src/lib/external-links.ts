import { openUrl } from "@tauri-apps/plugin-opener";
import { reportErrorToast } from "./error-report.js";

/** Hands the links in rendered text to the system's browser, never to the
 *  window. The app's `on_navigation` refuses one that gets past this. */
export function externalLinks(node: HTMLElement): () => void {
	function follow(event: MouseEvent) {
		if (!(event.target instanceof Element)) return;

		const href = event.target.closest("a")?.getAttribute("href");
		if (!href || href.startsWith("#")) return;

		event.preventDefault();
		if (/^(https?|mailto|tel):/i.test(href)) {
			openUrl(href).catch((error: unknown) =>
				reportErrorToast(error, "Could not open the link"),
			);
		}
	}

	// A middle click sends no `click` and would still navigate the window.
	node.addEventListener("click", follow);
	node.addEventListener("auxclick", follow);

	return () => {
		node.removeEventListener("click", follow);
		node.removeEventListener("auxclick", follow);
	};
}
