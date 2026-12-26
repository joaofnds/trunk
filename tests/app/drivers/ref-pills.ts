import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";
import { found, openContextMenu } from "./dom.js";

const REF_PILL = "g.overlay-pills foreignObject > span";
const OVERFLOW_BADGE = /^\+\d+$/;
const REF_HIT_AREA = "g.overlay-pills button";
const HOVERED_REFS = '[role="menu"][aria-label="Refs on this commit"]';
const HOVERED_REF = '[role="menuitem"]';

export class RefPillsDriver {
	constructor(private readonly menu: FakeMenu) {}

	labels(): string[] {
		const labels = document.querySelectorAll<SVGElement>(REF_PILL);

		return Array.from(labels)
			.map((label) => label.textContent?.trim() ?? "")
			.filter((label) => !OVERFLOW_BADGE.test(label));
	}

	async hoverOverflowBadge(label: string): Promise<void> {
		const badge = await waitFor(`the overflow badge beside ${label}`, () =>
			overflowBadge(label),
		);

		badge.dispatchEvent(new MouseEvent("mouseenter"));

		await waitFor(
			`the refs folded beside ${label}`,
			() => (this.hoveredRefs() ?? []).length > 0,
		);
	}

	leaveOverflowBadge(label: string): void {
		found(
			`the overflow badge beside ${label}`,
			overflowBadge(label),
		).dispatchEvent(new MouseEvent("mouseleave"));
	}

	enterHoveredRefs(): void {
		found(
			"the open list of refs",
			document.querySelector(HOVERED_REFS),
		).dispatchEvent(new MouseEvent("mouseenter"));
	}

	hoveredRefs(): string[] | null {
		const list = document.querySelector(HOVERED_REFS);
		if (!list) return null;

		return Array.from(list.querySelectorAll(HOVERED_REF)).map(
			(ref) => ref.textContent?.trim() ?? "",
		);
	}

	async press(label: string): Promise<void> {
		const pill = await waitFor(`the ${label} pill`, () => refHitArea(label));

		pill.focus();
	}

	pressHoveredRef(name: string): void {
		const refs = document.querySelectorAll<HTMLElement>(
			`${HOVERED_REFS} ${HOVERED_REF}`,
		);

		found(
			`${name} in the open list of refs`,
			Array.from(refs).find((ref) => ref.textContent?.trim() === name) ?? null,
		).focus();
	}

	async hover(label: string): Promise<void> {
		const pill = await waitFor(`the ${label} pill`, () => refHitArea(label));

		pill.dispatchEvent(new MouseEvent("mouseenter"));
	}

	async openMenu(label: string): Promise<void> {
		const pill = await waitFor(`the ${label} pill`, () => refHitArea(label));

		await openContextMenu(pill, this.menu, `the ${label} pill`);
	}
}

function refHitArea(name: string): HTMLButtonElement | null {
	const areas = document.querySelectorAll<HTMLButtonElement>(REF_HIT_AREA);

	return (
		Array.from(areas).find(
			(area) => area.getAttribute("aria-label") === name,
		) ?? null
	);
}

function overflowBadge(label: string): HTMLButtonElement | null {
	const areas = document.querySelectorAll<HTMLButtonElement>(REF_HIT_AREA);

	return (
		Array.from(areas).find((area) =>
			area.getAttribute("aria-label")?.startsWith(`${label} and `),
		) ?? null
	);
}
