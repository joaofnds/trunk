const IMPLICIT_ROLES: Record<string, string> = {
	BUTTON: "button",
	TEXTAREA: "textbox",
	SELECT: "combobox",
	OPTION: "option",
	LI: "listitem",
	ASIDE: "complementary",
	NAV: "navigation",
	MAIN: "main",
	DIALOG: "dialog",
	H1: "heading",
	H2: "heading",
	H3: "heading",
	H4: "heading",
	H5: "heading",
	H6: "heading",
};

const INPUT_ROLES: Record<string, string> = {
	button: "button",
	submit: "button",
	reset: "button",
	checkbox: "checkbox",
	radio: "radio",
	text: "textbox",
	search: "searchbox",
	email: "textbox",
	url: "textbox",
	tel: "textbox",
};

export function roleOf(element: Element): string | null {
	const explicit = element.getAttribute("role")?.trim().split(/\s+/)[0];
	if (explicit) return explicit;

	if (element instanceof HTMLInputElement) {
		return INPUT_ROLES[element.type] ?? null;
	}

	if (element instanceof HTMLAnchorElement) {
		return element.hasAttribute("href") ? "link" : null;
	}

	return IMPLICIT_ROLES[element.tagName] ?? null;
}

function collapse(text: string | null | undefined): string {
	return (text ?? "").replace(/\s+/g, " ").trim();
}

function isField(
	element: Element,
): element is HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement {
	return (
		element instanceof HTMLInputElement ||
		element instanceof HTMLTextAreaElement ||
		element instanceof HTMLSelectElement
	);
}

export function nameOf(element: Element): string {
	const labelledBy = element.getAttribute("aria-labelledby");
	if (labelledBy) {
		return collapse(
			labelledBy
				.split(/\s+/)
				.map((id) => document.getElementById(id)?.textContent ?? "")
				.join(" "),
		);
	}

	const label = collapse(element.getAttribute("aria-label"));
	if (label) return label;

	if (isField(element)) {
		const labels = collapse(
			Array.from(element.labels ?? [])
				.map((l) => l.textContent)
				.join(" "),
		);
		if (labels) return labels;

		const placeholder = collapse(element.getAttribute("placeholder"));
		if (placeholder) return placeholder;
	} else {
		const text = collapse(announcedText(element));
		if (text) return text;
	}

	return collapse(element.getAttribute("title"));
}

function announcedText(node: Node): string {
	if (node instanceof Element && isHiddenItself(node)) return "";

	if (node.nodeType === Node.TEXT_NODE) return node.textContent ?? "";

	return Array.from(node.childNodes).map(announcedText).join("");
}

function isHiddenItself(element: Element): boolean {
	return (
		element.hasAttribute("hidden") ||
		element.getAttribute("aria-hidden") === "true" ||
		getComputedStyle(element).display === "none"
	);
}

export function isShown(element: Element): boolean {
	if (getComputedStyle(element).visibility === "hidden") return false;

	for (let node: Element | null = element; node; node = node.parentElement) {
		if (isHiddenItself(node)) return false;
	}

	return true;
}
