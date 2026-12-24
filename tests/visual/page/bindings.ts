import type { FakeMenu } from "../../app/fakes/menu.js";
import type { browserRings, FocusWalk } from "./focus-walk.js";
import type { clickAndHoldTabs, measureGroupToggle } from "./group-toggle.js";
import type {
	edgeMeetsCard,
	readRangeCards,
	readTail,
} from "./review-cards.js";

declare global {
	interface Window {
		// What the harness puts on the page before any of its own scripts run.
		__trunkInvoke(cmd: string, args: unknown): Promise<unknown>;
		__trunkHome(): Promise<string>;
		/** Commands sent to the host and not yet answered: zero is one half of "settled". */
		__trunkPending: number;
		/** Events the host emitted before a handler registered are delivered to it
		 *  on registration, so none is lost to the page's own load order. */
		__trunkOnEvent(handler: (event: string, payload: unknown) => void): void;
		__trunkDeliver(event: string, payload: unknown): void;

		// What the page puts on itself as it boots, for a driver to reach.
		/** The native menu the app shows, for a driver to choose from by label. */
		__trunkMenu: FakeMenu;

		// What the page puts on itself for a driver to read more than one element, or
		// between two frames.
		__trunkGroupToggle: {
			measure: typeof measureGroupToggle;
			clickAndHoldTabs: typeof clickAndHoldTabs;
		};
		__trunkReviewCards: {
			read: typeof readRangeCards;
			edgeMeets: typeof edgeMeetsCard;
			tail: typeof readTail;
		};

		// What the catalog's page puts on itself.
		__trunkFocus: {
			browserRings: typeof browserRings;
			watch: typeof FocusWalk.start;
		};
	}
}
