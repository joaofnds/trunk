import { aa, aaa, apart, graphic, type Section, type Stack } from "../audit.js";
import { Stylesheet } from "../stylesheet.js";
import { SYNTAX } from "./inks.js";
import {
	CARD,
	FENCE,
	LINE_TINTS,
	PAGE,
	RAISED,
	SURFACE,
	tint,
} from "./surfaces.js";
import { wordChecks } from "./words.js";

const actions = Stylesheet.read("src/components/diff/DiffActionGroup.svelte");
const button = Stylesheet.read("src/lib/ui/Button.svelte");
const blame = Stylesheet.read("src/components/diff/BlameCell.svelte");
const avatar = Stylesheet.read("src/components/Avatar.svelte");
const list = Stylesheet.read("src/components/diff/ExactVirtualList.svelte");

const TINTED_LINES = Object.entries(LINE_TINTS);

const CHANGED_WORDS: Section = {
	title: "Changed words",
	checks: (["add", "delete"] as const).flatMap((origin) => {
		const word = `--color-diff-word-${origin}-bg`;

		return [
			...wordChecks(origin, [SURFACE, ...LINE_TINTS[origin]], word),
			...wordChecks(
				`selected ${origin}`,
				[SURFACE, ...LINE_TINTS[`selected ${origin}`]],
				word,
			),
		];
	}),
};

const SYNTAX_HUES: Section = {
	title: "Syntax hues on each kind of line",
	checks: TINTED_LINES.flatMap(([line, tints]) =>
		SYNTAX.map((hue) =>
			aaa(`${hue} on ${line}`, {
				ink: `--color-syn-${hue}`,
				on: [SURFACE, ...tints],
			}),
		),
	),
};

const INVISIBLES: Section = {
	title: "Invisible characters",
	checks: [
		...TINTED_LINES.map(([line, tints]) =>
			aaa(`mark on ${line}`, {
				ink: "--color-invisible",
				on: [SURFACE, ...tints],
			}),
		),
		...TINTED_LINES.map(([line, tints]) =>
			aaa(`trailing whitespace on ${line}`, {
				ink: "--color-trailing-ws-fg",
				on: [SURFACE, ...tints, "--color-trailing-ws-bg"],
			}),
		),
	],
};

const HUNK = "--color-hunk-header";
const ACTIONS = actions.rule("fieldset::before").valueOf("background");
const ACTION_HOVER = button.rule(".compact-header").valueOf("--color-hover");

const HEADERS: Section = {
	title: "File and hunk headers",
	checks: [
		aaa("hunk location", { ink: "--color-text", on: [HUNK] }),
		aa("hunk scope", { ink: "--color-text-muted", on: [HUNK] }),
		aa("file location", { ink: "--color-text-muted", on: [SURFACE] }),
		aaa("file name", { ink: "--color-text", on: [SURFACE] }),
		aaa("scope label", { ink: "--color-text", on: [ACTIONS] }),
	],
};

const GUTTER: Section = {
	title: "Gutter of a selected line under the pointer",
	checks: (["add", "delete"] as const).flatMap((origin) => {
		const line: Stack = [
			PAGE,
			...LINE_TINTS[`selected ${origin}`],
			tint("--color-hover", 60),
		];

		return [
			graphic(`${origin} sign`, { ink: `--color-diff-${origin}`, on: line }),
			aaa(`${origin} number`, { ink: "--color-text-strong", on: line }),
		];
	}),
};

const ACTION_GLYPHS: Section = {
	title: "Action glyphs at rest and under the pointer",
	checks: [
		...Object.entries({
			Comment: "--color-accent",
			Discard: "--color-danger",
			Stage: "--color-success",
			Unstage: "--color-warning",
		}).flatMap(([action, ink]) => [
			graphic(`${action} on its group`, { ink, on: [ACTIONS] }),
			...Object.entries({
				group: ACTIONS,
				file: SURFACE,
				hunk: HUNK,
			}).flatMap(([scope, surface]) => [
				graphic(`${action} ${scope} hover`, {
					ink,
					on: [surface, ACTION_HOVER],
				}),
				graphic(`${action} ${scope} pressed`, {
					ink,
					on: [surface, "--color-selected-segment"],
				}),
			]),
		]),
		graphic("selected lines Comment", { ink: "--color-accent", on: [RAISED] }),
		graphic("selected lines Comment hover", {
			ink: "--color-accent",
			on: ["--color-hover"],
		}),
	],
};

const VIEWPORT = ".exact-virtual-viewport";
const RANGE_EDGE = list.rule(VIEWPORT).valueOf("--comment-range-edge");
const ACTIVE_RANGE = list.rule(VIEWPORT).valueOf("--comment-range-active");
const ACTIVE_NUMBER = list
	.rule(VIEWPORT)
	.valueOf("--range-number-color")
	.replace("var(--comment-range-active)", ACTIVE_RANGE);
const FLASHING_NUMBER = list
	.rule(".range-edge-row:has(:global(.diff-line[data-lit]))")
	.valueOf("--range-number-color");

const COMMENT_RANGE: Section = {
	title: "Range of lines a comment covers",
	checks: [
		...TINTED_LINES.flatMap(([line, tints]) => {
			const resting: Stack = [SURFACE, ...tints];
			const flashing: Stack = [...resting, "--color-hunk-flash"];

			return [
				graphic(`edge on ${line}`, { ink: RANGE_EDGE, on: resting }),
				graphic(`edge on flashing ${line}`, {
					ink: ACTIVE_RANGE,
					on: flashing,
				}),
				aa(`active line number on ${line}`, {
					ink: ACTIVE_NUMBER,
					on: resting,
				}),
				aa(`active line number on flashing ${line}`, {
					ink: FLASHING_NUMBER,
					on: flashing,
				}),
			];
		}),
		graphic("active edge beside its card", {
			ink: ACTIVE_RANGE,
			on: [SURFACE],
		}),
		aa("active scope on a card header", {
			ink: ACTIVE_RANGE,
			on: ["--color-comment-card-header-bg"],
		}),
	],
};

const POINTED_RUN = blame.rule(".pointed").valueOf("background");
const DISC_INK = avatar.rule(".colored").valueOf("color");

const BLAME: Section = {
	title: "Blame column",
	checks: Array.from({ length: 8 }, (_, index) => `--author-${index}`)
		.flatMap((author) => [
			aaa(`${author} initials on their disc`, { ink: DISC_INK, on: [author] }),
			apart(`${author} disc against the column`, {
				fill: [SURFACE, author],
				beside: [SURFACE],
				target: 3,
			}),
			aaa(`${author} name and age under the pointer`, {
				ink: "--color-text",
				on: [SURFACE, POINTED_RUN.replaceAll("var(--author)", author)],
			}),
		])
		.concat(
			[
				{ part: "name", ink: "--color-text" },
				{ part: "age", ink: "--color-text-muted" },
			].map(({ part, ink }) =>
				aa(`${part} while another author is pointed at`, {
					ink,
					on: [SURFACE],
					opacityToken: blame
						.rule(".passed-by .blame-label")
						.valueOf("opacity"),
				}),
			),
		),
};

const RENDERED_MARKS: Section = {
	title: "Marks in rendered Markdown, alone on the page",
	checks: (["add", "delete"] as const).flatMap((origin) => {
		const mark: Stack = [PAGE, `--color-md-word-${origin}-bg`];

		return [
			aaa(`${origin} text`, { ink: "--color-diff-text", on: mark }),
			aaa(`${origin} text inside a code span`, {
				ink: "--color-diff-text",
				on: [...mark, "--color-muted-bg"],
			}),
			graphic(`${origin} strike or underline`, {
				ink: `--color-diff-${origin}`,
				on: mark,
			}),
			apart(`${origin} mark stands apart from the page`, {
				fill: [PAGE],
				beside: mark,
				target: 2,
			}),
		];
	}),
};

const RENDERED_FOLDS: Section = {
	title: "Notes where rendered Markdown hides lines",
	checks: Object.entries({
		"the page": [PAGE],
		"a code block": FENCE,
	} satisfies Record<string, Stack>).map(([place, on]) =>
		aa(`note on ${place}`, { ink: "--color-text-muted", on }),
	),
};

const TASK_BOXES: Section = {
	title: "Task boxes in rendered Markdown",
	checks: [
		graphic("tick on a done task's box", {
			ink: "--color-text-strong",
			on: ["--color-accent-deep"],
		}),
		...Object.entries({
			"the page": [PAGE],
			"an added block": [PAGE, ...LINE_TINTS.add],
			"a removed block": [PAGE, ...LINE_TINTS.delete],
			"a comment": [CARD],
		} satisfies Record<string, Stack>).flatMap(([place, on]) => [
			graphic(`rim of an open task's box on ${place}`, {
				ink: "--color-text-subtle",
				on,
			}),
			graphic(`fill of a done task's box on ${place}`, {
				ink: "--color-accent-deep",
				on,
			}),
		]),
	],
};

export const DIFF: readonly Section[] = [
	CHANGED_WORDS,
	SYNTAX_HUES,
	INVISIBLES,
	HEADERS,
	GUTTER,
	ACTION_GLYPHS,
	COMMENT_RANGE,
	BLAME,
	RENDERED_MARKS,
	RENDERED_FOLDS,
	TASK_BOXES,
];
