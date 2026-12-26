import { aa, aaa, graphic, type Section, type Stack } from "../audit.js";
import { Stylesheet } from "../stylesheet.js";
import { THREAD_STATES } from "./inks.js";
import { COMMIT_LINK, COMMIT_LINK_FOCUS } from "./links.js";
import { CARD, CARD_HEADER, PAGE, SURFACE, tint } from "./surfaces.js";

const CURSOR_RING = Stylesheet.read("src/components/review/ThreadCard.svelte")
	.rule(".comment-card[data-cursor]")
	.valueOf("outline")
	.replace(/^\d+px solid /, "");

const PILLS: Section = {
	title: "Review state pills and counts",
	checks: THREAD_STATES.flatMap((state) => {
		const ink = `--color-thread-${state}`;
		const fill = state === "dismissed" ? "--color-hover" : tint(ink, 12);

		return [
			aaa(`${state} count pill`, { ink: "--color-on-accent", on: [ink] }),
			aaa(`${state} label on a card`, { ink, on: [CARD, fill] }),
			aaa(`${state} label on the panel`, { ink, on: [SURFACE, fill] }),
			aaa(`${state} comments of a resting row`, { ink, on: [SURFACE] }),
			aaa(`${state} comments of a row under the pointer`, {
				ink,
				on: ["--color-hover"],
			}),
			aaa(`${state} comments of a selected row`, {
				ink,
				on: ["--color-selected-row"],
			}),
		];
	}),
};

const CARDS: Section = {
	title: "Review cards",
	checks: [
		...[CARD, SURFACE].map((surface) =>
			graphic(`ring of the thread the keys reached, on ${surface}`, {
				ink: CURSOR_RING,
				on: [surface],
			}),
		),
		aaa("filter", { ink: "--color-text", on: [SURFACE] }),
		aaa("agent name", { ink: "--color-accent-alt", on: [CARD] }),
		aaa("file of a comment that lost its place", {
			ink: "--color-text-subtle",
			on: [SURFACE],
		}),
		aaa("count of a state the tally hides", {
			ink: "--color-text-subtle",
			on: [SURFACE],
		}),
		aaa("excerpt line number", { ink: "--color-text-muted", on: [CARD] }),
		...(["add", "delete"] as const).flatMap((origin) =>
			[CARD, PAGE].map((surface) =>
				aaa(`excerpt line number, ${origin}, on ${surface}`, {
					ink: "--color-text-muted",
					on: [surface, `--color-diff-${origin}-bg`],
				}),
			),
		),
	],
};

const REPLY: Stack = [CARD, tint("--color-accent-alt", 6)];

const LINKS: Section = {
	title: "Links to a commit under review",
	checks: Object.entries<Stack>({
		"hash chip": ["--color-surface-chip"],
		"comment card": [CARD],
		"agent reply": REPLY,
		"fenced code in an agent reply": [...REPLY, "--color-muted-bg"],
	}).flatMap(([place, on]) => [
		aaa(`link on ${place}`, { ink: COMMIT_LINK, on }),
		graphic(`focus ring on ${place}`, { ink: COMMIT_LINK_FOCUS, on }),
	]),
};

const UNREAD: Section = {
	title: "Unread marks",
	checks: Object.entries({
		"a card header": CARD_HEADER,
		"a settled card header": CARD,
		"the panel header": SURFACE,
	}).flatMap(([place, surface]) => [
		aaa(`label on ${place}`, { ink: "--color-accent-strong", on: [surface] }),
		graphic(`dot on ${place}`, { ink: "--color-accent", on: [surface] }),
	]),
};

const COMMITS: Section = {
	title: "Review marks on a commit row",
	checks: [
		aaa("message in the review session", {
			ink: "--color-text",
			on: [SURFACE, "--color-review-session"],
		}),
		aaa("author and date in the review session", {
			ink: "--color-text-muted",
			on: [SURFACE, "--color-review-session"],
		}),
		aaa("message on the pending base", {
			ink: "--color-text",
			on: [SURFACE, "--color-warning-bg"],
		}),
		aa("author and date on the pending base, while a range is picked", {
			ink: "--color-text-muted",
			on: [SURFACE, "--color-warning-bg"],
		}),
		graphic("ring of the pending base", {
			ink: "--color-warning",
			on: [SURFACE, "--color-warning-bg"],
		}),
	],
};

export const REVIEW: readonly Section[] = [
	PILLS,
	CARDS,
	LINKS,
	UNREAD,
	COMMITS,
];
