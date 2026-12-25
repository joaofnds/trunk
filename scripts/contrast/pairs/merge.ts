import {
	aaa,
	type Check,
	graphic,
	type Section,
	type Stack,
} from "../audit.js";
import { SYNTAX } from "./inks.js";
import { PAGE, RAISED, SURFACE, tint } from "./surfaces.js";
import { wordChecks } from "./words.js";

const SIDES = {
	current: { ink: "--color-merge-current", soft: "--color-accent-bg" },
	incoming: {
		ink: "--color-merge-incoming",
		soft: "--color-merge-incoming-bg",
	},
} as const;
type Side = keyof typeof SIDES;

const EACH_SIDE: readonly Side[] = ["current", "incoming"];

function codeChecks(name: string, line: Stack): Check[] {
	return [
		...SYNTAX.map((hue) =>
			aaa(`${name} syntax ${hue}`, { ink: `--color-syn-${hue}`, on: line }),
		),
		aaa(`${name} plain text`, { ink: "--color-diff-text", on: line }),
		aaa(`${name} line number`, { ink: "--color-text-muted", on: line }),
		aaa(`${name} whitespace`, { ink: "--color-invisible", on: line }),
		aaa(`${name} trailing whitespace`, {
			ink: "--color-trailing-ws-fg",
			on: [...line, "--color-trailing-ws-bg"],
		}),
	];
}

function sideChecks(side: Side): Check[] {
	const word = `--color-merge-${side}-word`;
	const line: Stack = [PAGE, `--color-merge-${side}-line`];
	const untaken: Stack = [PAGE, `--color-merge-${side}-line-faint`];

	return [
		...codeChecks(side, line),
		...wordChecks(side, line, word),
		graphic(`${side} take icon`, { ink: "--color-text-muted", on: line }),
		graphic(`${side} taken icon`, { ink: "--color-success", on: line }),
		graphic(`${side} remove icon`, { ink: "--color-danger", on: line }),
		graphic(`${side} line rail`, { ink: SIDES[side].ink, on: line }),
		...codeChecks(`untaken ${side}`, untaken),
		...wordChecks(`untaken ${side}`, untaken, word),
		graphic(`untaken ${side} take icon`, {
			ink: "--color-text-muted",
			on: untaken,
		}),
	];
}

const LINES: Section = {
	title: "Merge sides and the lines around a conflict",
	checks: [...codeChecks("context", [PAGE]), ...EACH_SIDE.flatMap(sideChecks)],
};

const BARS: Section = {
	title: "Buttons and chips on the bars of a merge side",
	checks: [
		...EACH_SIDE.flatMap((side) => {
			const { ink, soft } = SIDES[side];

			return [
				aaa(`${side} Take button label`, { ink, on: [SURFACE, soft] }),
				aaa(`${side} chip label`, { ink, on: [SURFACE, tint(ink, 14)] }),
				aaa(`${side} partly taken status`, {
					ink,
					on: [SURFACE, tint(ink, 9)],
				}),
			];
		}),
		aaa("taken status", {
			ink: "--color-success",
			on: [SURFACE, "--color-success-bg"],
		}),
		aaa("unresolved status", { ink: "--color-text-muted", on: [SURFACE] }),
	],
};

const OUTPUT: Section = {
	title: "Merge Output",
	checks: [
		aaa("text", { ink: "--color-text", on: [PAGE] }),
		graphic("caret", { ink: "--color-text", on: [PAGE] }),
		graphic("seam where a conflict has nothing taken", {
			ink: "--color-warning",
			on: [PAGE],
		}),
		aaa("conflicts left", { ink: "--color-warning", on: [SURFACE] }),
		aaa("all resolved", { ink: "--color-success", on: [SURFACE] }),
		aaa("key legend", { ink: "--color-text-muted", on: [SURFACE] }),
		aaa("chooser status", { ink: "--color-text-muted", on: [RAISED] }),
		aaa("chooser Take Both", { ink: "--color-text", on: [RAISED] }),
		aaa("chooser Take Current", {
			ink: SIDES.current.ink,
			on: [RAISED, SIDES.current.soft],
		}),
		aaa("chooser Take Incoming", {
			ink: SIDES.incoming.ink,
			on: [RAISED, SIDES.incoming.soft],
		}),
	],
};

export const MERGE: readonly Section[] = [LINES, BARS, OUTPUT];
