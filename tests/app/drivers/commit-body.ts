const BODY = '[data-testid="commit-body"]';

export function commitBody(): HTMLElement | null {
	return document.querySelector<HTMLElement>(BODY);
}

export function bodyToggle(): HTMLButtonElement | null {
	const buttons = Array.from(
		document.querySelectorAll<HTMLButtonElement>("button"),
	);
	return (
		buttons.find((b) =>
			/^Show (more|less)$/.test(b.textContent?.trim() ?? ""),
		) ?? null
	);
}
