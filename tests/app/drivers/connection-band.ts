import { waitFor } from "../harness/wait.js";
import type { AppClock } from "./app-clock.js";
import { outsideInert, textOf } from "./dom.js";

const BAND = 'section[aria-label^="Connection to "]';

/** What the band over the shown repository says: its sentence, the lines under
 *  it, and the buttons it offers. */
export interface Band {
	readonly says: string;
	readonly lines: readonly string[];
	readonly offers: readonly string[];
}

/** What the band over the shown repository says of the machine it is on, while
 *  that machine cannot be reached. */
export interface NotConnected {
	readonly says: string;
	/** Why the last try at connecting failed, when one was made. */
	readonly reason: string | null;
	/** What Trunk does next. */
	readonly next: string | null;
	readonly offers: readonly string[];
}

/** The band over the shown repository, which speaks of the machine it is on. */
export class ConnectionBandDriver {
	constructor(private readonly clock: AppClock) {}

	/** What the band says, or null while it says nothing. */
	read(): Band | null {
		const band = shownBand();
		const says = textOf(band?.querySelector('[role="status"]'));
		if (!band || says === "") return null;

		const lines = Array.from(band.querySelectorAll("p")).map(textOf);
		const offers = Array.from(band.querySelectorAll("button")).map(textOf);

		return { says, lines, offers };
	}

	/** What the tab says about a machine it is not connected to, or null while
	 *  it says nothing. */
	notConnected(): NotConnected | null {
		const band = this.read();
		if (!band) return null;

		const { says, lines, offers } = band;
		const [reason, next] = lines.length > 1 ? lines : [null, lines[0]];

		return { says, reason: reason ?? null, next: next ?? null, offers };
	}

	/** What the tab says about a machine it is not connected to, once it says
	 *  why, which is when a try at connecting has failed. */
	saysWhyNotConnected(): Promise<NotConnected> {
		return this.clock.elapseUntil(
			"why the tab says it is not connected",
			() => {
				const said = this.notConnected();

				return said?.reason ? said : null;
			},
		);
	}

	/** Presses Retry on what the tab says of the machine it is not connected to. */
	retry(): Promise<void> {
		return this.press("Retry");
	}

	/** Presses the button the band offers as `label`. */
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
			outsideInert,
		) ?? null
	);
}
