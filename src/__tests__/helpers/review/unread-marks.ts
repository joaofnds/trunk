import { screen, within } from "@testing-library/svelte";
import { aThreadId } from "../review-ids.js";
import type { ReviewPanelHost } from "../review-panel-host.js";
import { LOOKING } from "./marked-seen.js";
import { answerOn, cardOf, scrollIntoView } from "./replies-in-view.js";
import { answered, seen } from "./unread-answers.js";

export function unreadMark(): HTMLElement | null {
	return within(cardOf(aThreadId("c1"))).queryByText("Unread");
}

export function unreadCount(): string | null {
	return screen.queryByText(/unread thread/)?.textContent ?? null;
}

export function stateTallyText(): string | null {
	return screen.getByRole("list", { name: "Show threads by state" })
		.textContent;
}

export async function readWhileInView(host: ReviewPanelHost) {
	host.holdsOnMain(answered("c1"));
	const view = await host.open(LOOKING);
	await scrollIntoView(cardOf(aThreadId("c1")), answerOn(aThreadId("c1")));
	host.holdsOnMain(seen(answered("c1")));
	await host.refresh();

	return view;
}
