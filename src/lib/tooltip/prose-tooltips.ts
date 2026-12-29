import type { Attachment } from "svelte/attachments";

const CHANGED = ".md-word-add, .md-word-delete, .md-added, .md-removed";

/** Says in the app's tooltip what rendered prose leaves out: where a link leads,
 *  and what a changed picture is said to show. Two versions that differ there
 *  alone look the same. `html` is what the element shows. */
export function proseTooltips(
	html: string,
): Attachment<HTMLElement> | undefined {
	if (!/<(a|img)\b/.test(html)) return;

	return (prose) => {
		for (const link of prose.querySelectorAll("a")) {
			say(link, [
				...Array.from(link.querySelectorAll("img"), pictureLines).flat(),
				takenTitle(link),
				addressUnsaid(link),
			]);
		}
		for (const picture of prose.querySelectorAll("img")) {
			if (!picture.closest("a")) say(picture, pictureLines(picture));
		}
	};
}

function say(element: HTMLElement, lines: readonly string[]): void {
	const text = lines.filter((line) => line !== "").join("\n");
	if (text !== "") element.dataset.tooltip = text;
}

function pictureLines(picture: HTMLImageElement): string[] {
	const title = takenTitle(picture);

	return picture.closest(CHANGED)
		? [title, picture.alt, pictureAddress(picture)]
		: [title];
}

/** The browser would show it beside the tooltip. */
function takenTitle(element: HTMLElement): string {
	const title = element.title;
	element.removeAttribute("title");

	return title;
}

function addressUnsaid(link: HTMLAnchorElement): string {
	const address = link.getAttribute("href") ?? "";

	return address === link.textContent ? "" : address;
}

function pictureAddress(picture: HTMLImageElement): string {
	const address = picture.getAttribute("src") ?? "";
	if (!address.startsWith("trunk-asset:")) return address;

	const query = new URLSearchParams(address.slice(address.indexOf("?")));

	return query.get("path") ?? "";
}
