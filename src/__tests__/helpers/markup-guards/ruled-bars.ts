import { RULE } from "./css-rules.js";
import { drawnElements } from "./drawn-elements.js";

const BAR_UTILITY = /(?:^|:)(?:min-)?h-(?:bar|row|topbar)$/;
const RULE_UTILITY = /(?:^|:)border-[trblxyse](?:-\d+)?$/;

/** The bars markup rules with a border, which takes its pixel out of the height
 *  the bar's token declares and moves the text off the bar's middle. */
export function borderedBars(source: string): string[] {
	return drawnElements(source).flatMap((element) => {
		const { classes } = element;
		if (classes.includes("box-content")) return [];

		const bar = classes.find((word) => BAR_UTILITY.test(word));
		const rule = classes.find((word) => RULE_UTILITY.test(word));

		return bar && rule ? [element.offence(bar, rule)] : [];
	});
}

const BAR_HEIGHT =
	/height\s*:[^;]*var\(--(?:(?:bar|row|topbar)-h|diff-[\w-]+-height)\)/;
const BORDER_WIDTH = /(?:^|[\s;])border(?:-[a-z-]+)?\s*:\s*[1-9]/;

/** The same bars, ruled by a stylesheet. */
export function borderedBarRules(css: string): string[] {
	return Array.from(css.matchAll(RULE))
		.filter(([, , body]) => BAR_HEIGHT.test(body) && BORDER_WIDTH.test(body))
		.filter(([, , body]) => !body.includes("content-box"))
		.map(([, selector]) => selector.trim());
}
