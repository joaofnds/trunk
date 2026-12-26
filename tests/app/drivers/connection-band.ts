import { insideInert } from "../../../src/__tests__/helpers/inert.js";
import { textOf } from "../../../src/__tests__/helpers/shown-text.js";
import { waitFor } from "../harness/wait.js";
import type { AppClock } from "./app-clock.js";

const BAND = 'section[aria-label^="Connection to "]';

export interface Band {
	readonly says: string;
	readonly lines: readonly string[];
	readonly offers: readonly string[];
}

export interface NotConnected {
	readonly says: string;
	readonly reason: string | null;
	readonly next: string | null;
	readonly offers: readonly string[];
}

export class ConnectionBandDriver {
	constructor(private readonly clock: AppClock) {}

	read(): Band | null {
		const band = shownBand();
		const says = textOf(band?.querySelector('[role="status"]'));
		if (!band || says === "") return null;

		const lines = Array.from(band.querySelectorAll("p")).map(textOf);
		const offers = Array.from(band.querySelectorAll("button")).map(textOf);

		return { says, lines, offers };
	}

	notConnected(): NotConnected | null {
		const band = this.read();
		if (!band) return null;

		const { says, lines, offers } = band;
		const [reason, next] = lines.length > 1 ? lines : [null, lines[0]];

		return { says, reason: reason ?? null, next: next ?? null, offers };
	}

	saysWhyNotConnected(): Promise<NotConnected> {
		return this.clock.elapseUntil(
			"why the tab says it is not connected",
			() => {
				const said = this.notConnected();

				return said?.reason ? said : null;
			},
		);
	}

	retry(): Promise<void> {
		return this.press("Retry");
	}

	async press(label: string): Promise<void> {
		const button = await waitFor(
			`the band's ${label} button`,
			() =>
				Array.from(shownBand()?.querySelectorAll("button") ?? []).find(
					(button) => textOf(button) === label,
				) ?? null,
		);

		button.click();
	}
}

/** The connection band of the repository the window shows. Every tab keeps its
 *  repository mounted, and an inactive tab's is inert. */
function shownBand(): HTMLElement | null {
	return (
		Array.from(document.querySelectorAll<HTMLElement>(BAND)).find(
			(element) => !insideInert(element),
		) ?? null
	);
}
